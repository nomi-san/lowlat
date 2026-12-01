# Changelog

Newest first. One entry per phase; approach changes and gate revisions go in
[impl-plan.md](impl-plan.md) instead.

## 2026-12-01 - A host with no GPU leaves the processor to the application

### Changed
- **The processor's conversion skips what did not change** ([07 §2.3](07-platforms.md)): a
  stripe of sixteen rows that reads as it did when the picture was last converted is kept, and
  the digest is of the source. 1080p in ordinary memory: 3.2 ms a picture changed, 1.1 unchanged.
- **An encoder on the processor refines a picture once it has held still for 100 ms**, not
  between the frames of something moving, and **slices across half the cores** rather than
  `auto`, which is one and a half threads a core.

### Fixed
- **The handles every framebuffer read was given are closed** when its description goes. The
  kernel answers each read with new handles, and none was ever closed: an hour of capture
  attributed 93 GB of buffers to the host, the compositor's few buffers counted once per handle,
  and kept alive any buffer the compositor let go of. Every capture path read this way.

### Checked
- **Handles closed**: the host's attributed buffer memory read 0 throughout 80 s of streaming,
  where it had grown to 93 GB.
- **A game drawing in software on four cores, streamed while the camera turns**: the stream
  went from 60 pictures a second to the game's own 27, and the host from half a core to a
  quarter. In one run of the game, the same view: 25-28 frames a second streaming, 28-30 with
  the host stopped.

### Added
- **The session says when an application has locked the pointer** ([07 §2.1](07-platforms.md)):
  a plugin inside the compositor publishes the lock on the session bus, the helper announces
  `pointer` and says the state on change, and the scanout display reports it as the intent
  ([05 §8.2](05-host.md)). Until now the intent was never said on Linux, so a pointer locked and
  still drawn left a guest moving it absolutely, which a locked pointer ignores.

### Checked
- **A stock client on Android against KDE Plasma 6.3 on Wayland**, a page locking the pointer
  without hiding it: relative motion while locked, the guest's own pointer back once Escape let it
  go; and with the pointer hidden as well, the plane's path as before.

### Not run
- A game, another compositor, and the helper restarted while the pointer is locked.

## 2026-11-30 - A host with no GPU: the software encoder and the processor's conversion

### Added
- **The software encoder** ([05 §4](05-host.md)), chosen with `--encoder software`: the machine's
  own libavcodec through the loader the client's decoder already uses, which now resolves the
  encode entry points too and reads where a frame keeps its picture type and timestamp off a
  fresh frame, since one major dropped the field before them. `libx264`, then `libopenh264`.
  **HEVC is refused, not coded**: measured at 42 ms a picture at 1080p on four cores against
  10.6 for H.264, so the stream drops it as any preference a device cannot meet.
- **The processor's conversion** ([07 §2.3](07-platforms.md)): a linear scanout mapped and
  converted on the processor, in bands on every core, as a fourth pipeline beside the two
  interfaces and the ring; its picture reaches the software encoder through the display's
  registration, as a hardware encoder's does.

### Checked
- **A stock client on Android against KDE Plasma on Wayland, KWin compositing in software**
  (`KWIN_COMPOSE=Q`), no compute interface in use: the desktop streamed, pointer and buttons
  reached it through the kernel, sound reached the guest, the session helper connected with its
  four capabilities, and the host, its helper and the desktop came back unattended across a
  restart. 1024x768 moving throughout: conversion 1.1 ms, encode 3.6 ms.

### Not run
- 1080p live (no display here goes that large; converted from memory in 3.0 ms), a virtual
  machine's own display device, and a game taking the pointer.

## 2026-11-28 - A Windows peer's Alt Gr on a Linux host

### Fixed
- **A Windows peer's Alt Gr types the third level on a Linux host** ([05 §7](05-host.md)). Such a
  peer sends it as a left Control and then the right Alt, which is how its platform represents
  the shift, and both went down: below a display server the right Alt is the shift by itself,
  so every glyph on the third level -- `@`, `{`, `[` and the euro sign on a German layout --
  arrived as a control chord and typed nothing. A left Control the peer's mask reports is no
  longer pressed under a held right Alt, and one held is let go as the right Alt goes down. A
  left Control and the right Alt held together on purpose now reach a Linux host as the right
  Alt alone. Windows hosts are unchanged: the system makes Alt Gr of the pair.

### Checked
- **A stock client on Windows 11 with a German keyboard layout, against KDE Plasma 6.8.3 on
  Wayland with the session's layout German** (CachyOS, a Ryzen 7 5800U laptop): before the change
  Alt Gr with Q, E, 7, 8, 9 and 0 typed nothing through the stream, while the same keys typed
  `@`, the euro sign, `{`, `[`, `]` and `}` on either machine's own keyboard; after it they typed
  through the stream as well. With the client's layout English its platform sends the right Alt
  alone, and the host's layout types them with or without the change.

### Not run
- An X11 session (the same kernel input path, below the display server), and a peer on another
  platform holding a left Control and the right Alt together.

## 2026-11-28 - Sixteen-bit scanout checked, and its conversion probe reads it whole

### Fixed
- **The conversion probe reads a sixteen-bit picture whole.** The read-back is sized by the
  format since 2026-11-26, eight bytes a pixel at sixteen bits a channel, but the probe's
  comparison still stepped four at a time: it read half of one pixel and half of the next and
  reported an error of 64 a channel for a conversion that was right.

### Checked
- **The 2026-11-26 sixteen-bit change on a Ryzen 7 5800U laptop** (its integrated GPU on the open
  Vulkan driver, Mesa 26.3.1), KDE Plasma 6.8.3 on Wayland with "Prefer color accuracy": the
  scanout was `AB48` under modifier `0x0200000000401a01`, which capture refused before
  ("unrecognised pixel format 0x38344241"); now it imports, and the round trip through the
  conversion comes back within 0.49 a channel, 0.50 over saturated pixels, at 1.5 ms a picture at
  2880x1800 (2.2 on battery). The probe said 64 a channel for the same conversion before its fix.
  Not streamed to a guest in that mode here.

## 2026-11-28 - The clipboard at login waited for 15 s at most

### Changed
- **The session helper waits at most 15 s for KDE's clipboard at a login, not 30**
  ([07 §5.1](07-platforms.md)): Klipper arrived within two seconds of the shell even at the first
  login after a boot, and the wait is what a login on a KDE desktop without Klipper goes without
  its helper -- its modes, layout and screen hold, not just the clipboard.

### Checked
- **Plasma 6.8.3 on Wayland, CachyOS, a Ryzen 7 5800U laptop, Plasma Login Manager**: before the
  2026-11-26 change the helper was refused 9 ms after it started and the session had no
  clipboard; with it the clipboard answered 0.5 to 1.1 s after the helper started at five logins,
  one the first after a boot, and copied text crossed both ways from the first guest. Klipper was
  absent at the helper's first ask every time, and arrived 0.35 to 1.03 s after the shell was
  ready at three logins and 1.19 to 1.76 s at the first after a boot, bounded by the helper's
  half-second asks. The cap's own end, a desktop without Klipper, was not run.

## 2026-11-27 - The pen, touch and characters through a running host

### Checked
- **A live run** ([05 §7](05-host.md)): this host elevated, its guest the demo over the
  network with a script of its own, into a window of the test's own (labelled) -- a pen stroke
  through the pen call, two contacts dragged and lifted in turn, two cancelled together by one's
  cancel, characters past U+FFFF among them, and forty pairs of a key and a character either way
  round, with keys on the batch input call and then on the input driver's keyboard. Every one
  arrived as sent, the cancelled contacts as cancelled, the pairs in order on both ways in. Not
  run: the service's own host.

## 2026-11-27 - A decoder chosen while another opens

### Fixed
- **A decoder chosen while the one before it was still opening was never taken**
  ([10 §5](10-client.md)): each pass of the decode thread -- a decoder's loop, the idle one,
  the search for a lost GPU -- counted the switches made before it began as already seen, so a
  choice made while a decoder opened, or before the thread first ran, waited for the next
  switch and the application's call did nothing. The thread now counts from the moment the
  choice it began with was made, across every pass. Two of its tests, which switched 20 ms
  after starting their thread, waited for ever under the whole Windows run when the thread
  started later than that.

### Checked
- A switch made before a pass begins is taken, by a decoder's loop and by the idle one; each
  broken once -- the count read as the pass begins -- and caught. The decode tests under the
  whole Windows run, the two that waited among them. The Windows bar, whose one failure is a
  host's timing test that passes alone five times in five; the Linux bar on the client.

## 2026-11-27 - Characters on the host, on Windows

### Added
- **A guest's characters are typed as no key at all on Windows** ([05 §7](05-host.md)), read
  from this host's own message on the pen's opcode ([01 §11.1](01-protocol.md)): one message
  per character, past U+FFFF too, typed as it arrives with nothing held; the keyboard's
  permission and, for a guest held to an application, the application in front, as a key's
  press; through the batch input call even where keys go through the input driver. On Linux
  they go nowhere yet.

### Checked
- The layout at its positions, every character read back, and only a character taken; the
  expansion -- typed with nothing held, the keyboard's permission and not the pointer's, a held
  guest's only in front, nothing typed for what is no character; the sink's units, pressed then
  released, for a character below U+10000 and past it; characters typed into a window of the
  test's own (labelled), clicked to the front, one past U+FFFF among them; characters sent as an
  application's own messages reaching a host. Each check broken once and caught, one of them
  live and one on Linux. The expansion allocates nothing (Linux). The Windows bar, where two of
  the client's decode-thread tests waited forever under the whole run and passed alone -- its
  unit tests 78 of 78, the two five times in five; the Linux bar on the four crates touched,
  whose one failure is again a test that needs a `localhost` answering on both families.

## 2026-11-26 - The clipboard waited for at login on KDE

### Fixed
- **The session helper waits up to 30 s for KDE's clipboard as it starts**
  ([07 §5.1](07-platforms.md)). Klipper loads inside the shell after the shell is up, and a
  helper that asked once at login was refused and announced no clipboard for the whole session.

### Checked
- **KDE Plasma 6.8.3 on Wayland, CachyOS, at a login**: the helper was refused about two seconds
  after the shell started before; with the wait, the clipboard crosses from the first guest of
  the session.

## 2026-11-26 - Sixteen-bit scanout, and a lit display that cannot be read says why

### Fixed
- **A display KWin scans out at sixteen bits a channel is captured** ([07 §3.1](07-platforms.md)).
  With Plasma's "Prefer color accuracy" KWin scans out `ABGR16161616`, a format the kernel
  binding crate has no name for, so reading the framebuffer failed and capture never started.
  The framebuffer is read by its raw code, and `ABGR16161616` and `XBGR16161616` import as
  sixteen-bit unsigned normalised channels through the same conversion.
- **A lit display that cannot be read says why, once for each reason** ([05 §2](05-host.md)).
  The walk across the devices kept only the last answer, so a device driving nothing after the
  lit one turned its reason into "no output is lit", and a guest saw "Host sent no video data"
  with nothing logged to say why.

### Checked
- **An AMD Radeon RX 580 on amdgpu, Mesa 26.3.1 (RADV for the import and conversion, radeonsi
  through VA-API for the encode), KDE Plasma 6.8.3 on Wayland, CachyOS, Prefer color accuracy
  on**: the scanout was `AB48` with modifier `0x2000001d1180400`; before, the host looped on `display: no output named <output> is lit`, and after,
  it logged `display: capturing <output> on /dev/dri/cardN` and streamed to stock Parsec
  clients.

## 2026-11-26 - Touch on the host, on Windows

### Added
- **A guest's touch is a touch surface of the host's own on Windows** ([05 §7](05-host.md)),
  read from this host's own message on the pen's opcode ([01 §11.1](01-protocol.md)): ten
  contacts per guest, every frame carrying every contact, a lift ending one and a cancel ending
  all as the device goes, told again every 100 ms while held, cancelled wherever the guest's
  input is let go of, and held to the window for a guest held to an application. On Linux it
  goes nowhere yet.

### Found
- **The system holds a still touch's messages back until it moves or lifts**, and one still for
  most of a second is its own press and hold, never the application's, as on a touchscreen; no
  setting of a window's or a device's changed that. A pen is not held back.

### Checked
- The contact's layout at its positions, read back, and only its mark taken; the expansion -- a
  slot's report and its defaults, slots kept and freed, ten at once, hovering, the cancel, the
  four release paths, a held guest's contact; the sink's frames carrying every contact, from the
  expander's own reports, and a contact's frame; two fingers into a window of the test's own
  (labelled), dragged with pauses only the refresh bridges, lifted in turn, then cancelled
  together; a contact sent as an application's own message reaching a host. Each check broken
  once and caught, one of them live and one on Linux. The expansion allocates nothing (Linux).
  The Windows bar, whose one failure is again the check of a port's reclaim, passing alone five
  times in five; the Linux bar on the four crates touched, whose one failure is again a test
  that needs a `localhost` answering on both families.

## 2026-11-26 - The pen on the host, on Windows

### Added
- **A guest's pen is a pen of the host's own on Windows** ([05 §7](05-host.md)): a synthetic
  pen of the system's for each guest, made at its first message on the guest's thread, its
  position placed as an absolute pointer's -- every display, and for a guest held to an
  application the window the picture shows -- with its pressure, turn, tilts, barrel button and
  eraser, a barrel button's double click one more lift and touch. It needs the pointer and the
  floor; a touch keeps the floor as a held button does, and for a held guest begins only where
  a click would land. Where the system has no synthetic pointer the pen drives the pointer. On
  Linux it still goes nowhere.
- **A pen in range is told again every 100 ms** while nothing new arrives: the system lifts a
  pen it hears nothing from 521 to 524 ms after its last frame (measured), as an ordinary lift.
- **What a pen holds is cancelled, never lifted**: a release of everything, the pointer
  withdrawn or lost, the application leaving the front and the guest's end destroy the guest's
  pen, which is what a window is told is a cancel; a frame's own cancel arrives as a lift, and a
  lift is a tap.

### Checked
- The expansion: the whole report and the ranges held, the eraser, leaving range, the double
  click, the stream byte, the pointer's gate, the cancel on each of the four paths, a held
  guest's touch on the window alone. The sink: the frame for every change, the pixel back from
  the axis value on a desktop left of the primary, the frame's parts. A stroke into a window of
  the test's own (labelled): down on the pixel asked, held a second and a half on the refresh
  alone, lifted, and a cancel seen as one. The pen through a host in the hermetic pair. Each
  check broken once and caught, two of them live and one on Linux. The expansion allocates
  nothing (Linux). The Windows bar; the Linux bar on the three crates touched, whose one failure
  is again a test that needs a `localhost` answering on both families.

## 2026-11-26 - The pen from the client (minor 40)

### Added
- **The client sends a pen** ([10 §8](10-client.md), [06 §3b](06-api.md)):
  `lowlat_client_send_pen` with a `lowlat_pen` and the `lowlat_pen_flag` bits, minor 40. Its
  position goes through the viewport as a pointer's does, the rest as given, on the first
  stream; a field past its range is refused. A pen touching down outside the picture is sent
  hovering, as a press there is not sent, and once it is down inside it is dragged anywhere,
  held to the edge, until it lifts. The message's layout is written once, in the core, for both
  ends ([01 §11.1](01-protocol.md)). This host still drops it ([05 §7](05-host.md)).

### Changed
- **01 §11.1 named opcode 30 "pen and touch"**; it is a pen's, and its layout is written out,
  the stream byte's other meaning with it: an established host drops a message whose byte is 3
  or more.

### Checked
- The layout's bytes at the protocol's positions; every flags byte, every stream and each
  field's ends read back as written; a stream byte from 3 is not a pen. The client's mapping
  through a scaled viewport, nothing before one, the touch guard and its reset by a release of
  everything; the pen reaching a host in its place among the keys; the call's ranges refused at
  the boundary. Each new check broken once and caught. The Windows bar, and the Linux bar on
  the three crates touched, whose one failure is a test that needs a `localhost` answering on
  both families, which the distribution's does not.

## 2026-11-22 - CI: vcpkg's packages kept per runner image

### Fixed
- **Every Windows run built FFmpeg again, 13 to 20 minutes of its step**, though the cache
  of vcpkg's packages was found every time: its key was the manifests alone, so the set saved
  once, on 2026-10-29, was restored by every run since and never saved again -- a cache whose
  key hit is not -- while vcpkg used none of it, finding a package only under the compiler and
  tools it was built with, which the image had moved. The key now names the runner's image as
  well, in CI and in the release build: the first run on each image builds the packages and
  keeps them, and the runs after it restore them.

### Checked
- The key's value formed as the step forms it; the cache's behaviour on the pushed branch's
  runs, a first one saving and a second restoring.

## 2026-11-22 - CI: the demo compiled by Visual Studio's own clang-cl

### Fixed
- **CI's Windows job stopped at the demo's build when its image moved on**, nothing of ours
  changed: the Windows Server 2025 image with Visual Studio 2026 went from 20261103.298 to
  20261116.315, its Visual Studio from 18.11 to 18.12 and MSVC from 14.51 to 14.52, whose
  standard library refuses a Clang older than 22, while the image's standalone LLVM stayed at
  20.1.8 -- first on the path, where the demo's preset finds `clang-cl`. The step now compiles
  the demo with Visual Studio's own clang-cl, found by the installer's query and named to
  CMake: it ships with the standard library it compiles against. The presets and a local build
  are as they were.

### Checked
- The installer's query and the path handed to CMake, in the step's own form, on the
  development machine against its compiler tools (its Visual Studio has no clang of its own);
  the step itself on the pushed branch's run.

## 2026-11-22 - W5.2 corrected: a duplicated desktop converted as before

### Fixed
- **Since W5.2 the duplicated desktop's conversion cost an AMD integrated GPU a tenth more**,
  found on review against the code before game mode: the place an application's window is
  drawn at was one constant read by every conversion, and asked in each sample's fetch it read
  the source's size four times a 2x2 block where once had served. On the Raphael integrated GPU
  the NV12 conversion of a 2560x1440 desktop went from 0.417 to 0.466 ms at the median and of
  1920x1080 from 0.237 to 0.264, the draws nine percent dearer; on the RX 9060 XT a hundredth
  dearer (0.0220 against 0.0222 ms); on the RTX 5060 the compute pass measured as before and the
  draws five percent dearer. **The placed conversion is a variant of its own now**
  ([05 §3](05-host.md)), compiled apart and made by the window source alone; every other picture
  is converted by the shaders byte for byte as they were before W5.2, which read no constant.

### Checked
- The shaders regenerated: the unplaced ones byte for byte those before W5.2, the placed ones
  added beside them. A test that no unplaced shader declares a constant and every placed one
  does, broken three ways and seen to fail. The conversion's GPU tests on the RTX 5060, the
  RX 9060 XT and the integrated GPU: the reference in every layout each writes, a placed picture
  on black and past an edge against its own unplaced conversion, a converter not made to place
  refusing a place (broken once and seen to fail), and the draws against the compute pass.
- The duplicated desktop's conversion timed against the code before W5.2, both built apart and
  run alternately three times, 2560x1440, 3000 conversions each: as before on all three GPUs --
  the integrated GPU's NV12 0.421 against 0.421 ms at the median (0.471 with W5.2's one shader),
  the RTX 5060's 0.028 against 0.028, the RX 9060 XT's alike within its noise. And the window's
  placed conversion against W5.2's: three percent cheaper on the integrated GPU (0.512 to 0.497
  ms for NV12), four on the RTX 5060's NV12 draws, alike elsewhere.

## 2026-11-22 - The reference host tells its guests as it closes

### Changed
- **Ctrl+C in the C# reference host tells every connected guest the host closed** before it
  stops ([examples/csharp](../examples/csharp/README.md)): each is ended with the disconnect
  status a client shows as the host having closed, and the host waits up to two seconds for them
  to go, its event loop reaping each, before the stop -- which tells a peer nothing, so each had
  waited out its own deadline to learn the host had gone.

### Checked
- The reference host's drive with no service behind it, unchanged; and Ctrl+C sent to its console
  while its signaling could reach nothing: it said it was closing, with no guest to tell, and
  exited cleanly. A session with a client is the maintainer's.

## 2026-11-22 - W5.2 corrected: a window the application hides gives way

### Fixed
- **A launcher's splash, hidden as its main window showed, held the picture on its last frame**
  -- found at W5's retest with established clients: the main window, given no front, waited unseen
  until the splash was destroyed. The window followed was kept until it closed, and a hidden one
  has not. A window of the application on the screen now comes before the one followed when that
  one is hidden or minimised, which keeps its last picture only where the application shows none
  ([05 §7.4](05-host.md)).

### Checked
- The choice between the window in front, the one followed, on the screen or not, and the
  application's topmost, each way, its two new rules each broken once and seen to fail.
- On the development machine, two windows of the test's own that never take the front, the first
  followed, then the second shown and the first hidden: the picture on the second 31 ms after;
  with the second hidden too, kept on it; the first shown again, back on it 27 ms after. With the
  rule as it was, still on the hidden first after 3 s.

## 2026-11-21 - W5.6: the pointer held to the application's window, Alt+Tab among its windows

### Changed
- **Every seat is held while a scope is set, the owner's too**, Guide included
  ([05 §7.4](05-host.md)): every seat is shown the application alone, and the owner, left free
  behind that picture, steered the whole desktop unseen -- its pointer anywhere on it, its Alt+Tab
  raising the system's switcher -- as W5's first session with a client found.

### Fixed
- **A held guest's click could land beside the application.** A click was judged at the window
  under the system's pointer, which follows a move on the input driver's mouse 0.15 to 0.4 ms late
  (measured): a move off the application and a click at once was judged on the application and
  landed on the window beside it, twelve times in twelve with the driver on. A click is now judged
  where the guest put the pointer.

### Built
- **The pointer stays on the window the picture shows** -- the application's window in front, on
  its display: a position past it kept at its edge, and a click or a scroll asked past it going
  nowhere rather than onto that edge, where a window's border resizes it. Motion by deltas goes in
  under the system's clip of that window, set by the host without widening a clip of the
  application's own, set again as the window moves, and let go by the host as the application
  leaves the front, the guest goes, its motion turns to positions or the scope is cleared -- the
  system lets go of it neither as another window takes the front nor as the window moves.
- **Tab under Alt brings the application's next window forward** in place of the system's
  switcher, which the picture would not show: the windows the switcher lists, in the order they are
  stacked at the first Tab, stepped on while Alt stays held, Shift backwards, a minimised one
  restored. **With none of them in front it brings the application's topmost forward**, whatever
  has the front -- found at the maintainer's retest, a launcher's main window left unfocused as its
  splash went: a held guest's keys went nowhere before Tab was looked at, and a lone window had
  nothing to step to.

### Checked
- The new checks of the input path -- the owner held, a position kept on the window, a click past
  it going nowhere and one on it judged at the guest's point, nothing of the window on the output,
  Alt+Tab's steps, the window cut to its display, the clip's rule, the order's steps, the desktop's
  pixels against the screen's, motion by deltas, a pad's Guide on the bus -- each broken once and
  seen to fail, twenty breaks.
- On the development machine, elevated as the signed-in user, the host's own input path given a
  guest's messages by a probe, the test applications and a window of the probe's own beside the
  application: a move off the application and a click at once -- **nothing reached the window
  beside it, twelve of twelve each way in, the owner's as well**, the application's window not
  resized; a click on the application went in; deltas held at the window's corner, the clip let go
  at the guest's next pass once another program was in front and at its next position; Alt+Tab,
  Alt+Tab again and Shift+Alt+Tab moved between the application's two windows each way in, a
  minimised one restored, the key typed after Alt's release reaching the window in front.
- From behind, the probe's own window in front, each way in: Alt+Tab brought the application's
  topmost window forward and the next Tab under the same Alt its other one, the key after Alt's
  release reaching it; the application's one window alone came forward; a Tab with no Alt moved
  nothing. Seven more breaks of the new checks, all seen to fail.

## 2026-11-21 - W5.2 corrected: the pointer over an application's window

### Fixed
- **A guest of an application was told the pointer hidden, always** -- found at W5's gate, with
  established clients on the reference host: each took its motion as relative and drew no
  pointer, the pointer seen on the host's own monitor alone. The output's duplication, kept for
  the pointer, is no witness of it while the window is captured with the pointer left out: it
  reports the pointer not visible throughout and gives no shape ([05 §8.2](05-host.md)). The
  window's pointer now takes its visibility from the system's show state and its shape from the
  system's own pointer, read from its pictures as it changes -- its two masks, its colour, or its
  colour with its mask as the alpha, the layouts the duplication gives.

### Checked
- A pointer of the test's own of two masks read back as them, pixel for pixel, and the system's
  arrow and text pointer as shapes of their own.
- On the development machine with the test applications, the window's pointer against the
  output's, moved over the application's window: before the fix the duplication said not visible
  for all but the first picture and the pointer was told hidden, three runs of three; after it,
  the same bits as the output's, and a hand and a text pointer shown by a window of the test's
  own both followed.

### Found, not changed
- **The duplication hands a colour pointer over premultiplied**, where the pointer's own pictures
  keep it straight, and the host sends it as straight: a colour pointer's soft edges go out a
  little darker from a duplicated output than from an application's window.

## 2026-11-21 - W5.5: the reference host holds its guests to an application

### Built
- **The C# reference host is an application's host**, through the C interface alone
  ([examples/csharp](../examples/csharp/README.md)): applications read from the file
  `LOWLAT_APPLICATIONS` names -- a name, a program with its arguments and working directory, its
  executables, whether the guests' keyboard and mouse go to the input driver, where its window is
  placed -- and in a session a key per application holds every guest but the owner to it and then
  starts it, `0` letting them go. `lowlatd` is not given game mode (W5 replanned the same day).
- **Started by the desktop's shell**, through the shell's own interfaces, so the application runs
  unelevated as the shell's child whatever the host runs as, with the signed-in user's own
  environment.
- **Its first window found by its executables and placed**: by the executables its process runs,
  never by the process the host started, which a launcher already running replaces; moved to the
  middle of its monitor's working area or of a named output's, that monitor asked of the system by
  the output's name.

### Checked
- On the development machine with no session, the test applications' launcher as the program:
  from an elevated host and an unelevated one, started fresh -- the launcher the shell's child,
  the client's process unelevated -- and handed to a launcher already running; the client's window
  found and moved to the second monitor's middle as asked. A session with a client is not run yet.
- **Found on the way**: an output's enumerated position is measured from the desktop's corner, the
  space absolute input is expressed against, so a window placed there missed by the offset of a
  monitor to the primary's left; the output's monitor is now asked of the system by its name.

## 2026-11-20 - W5.4: the scope through the C interface (minor 39)

### Built
- **An application holds the guests to an application through the library**, on Windows
  ([06 §3](06-api.md)): `lowlat_host_scope` -- a count and up to sixteen executables by their full
  paths -- set and read back by `lowlat_host_set_scope` and `lowlat_host_get_scope` while a host
  runs, declared on Windows alone as the input configuration is, and no part of the start
  configuration: no guest is seated before the application approves one, so a scope set after the
  start holds every guest from its admission. A count of zero lets everyone go.
- **A path the host could never match is refused**, nothing changed: a name alone, a path from a
  drive's current folder, an empty one, one not terminated or not UTF-8, and more paths than the
  structure holds.
- **A scope this process cannot show is taken, and the call says so**: `LOWLAT_SCOPE_NO_PICTURE`,
  a positive status. A host of the system account is refused the capture of a window and shows
  black; its guests stay held, since a refusal an application did not read would leave them on the
  whole desktop.
- The C# reference host binds both calls, sets and clears the scope in its offline drive, and
  holds the guests to `LOWLAT_SCOPE`'s executables on its `s` key.

### Measured
- **Asking the system's capture runtime costs 7 ms**, so the first set in a process asks it once
  -- 11 to 13 ms -- and keeps the answer; a set after it costs 0.014 to 0.018 ms at the median, as
  the signed-in user and elevated.

### Checked
- The layout, the round trip, every refusal, a scope held where nothing can be shown and nothing
  asked as one is cleared, each broken once and seen to fail; the shipped library driven from C;
  the header compiled alone and after the platform's headers, as C and as C++.
- On the development machine, a program of the tree's own set the test applications' executables
  as the scope while they ran, as the signed-in user and elevated: taken, read back as set,
  cleared; as the system account, `LOWLAT_SCOPE_NO_PICTURE` on every set, the scope held and read
  back. A session with a client is not run yet.
- **The input driver admits an administrator only elevated** ([11 §2.2](11-drivers.md)): the
  same program, switching the driver on through the input configuration, was refused as the
  signed-in user unelevated and taken from its elevated token and the system account -- so a host
  run as the signed-in user is run elevated to use it.

## 2026-11-20 - W5.3: the application's own sound

### Built
- **A held guest hears the application alone**, on Windows ([05 §9.7](05-host.md)): while the
  guests are held to an application, every seat hears the application's own processes in place
  of the output's mix -- each process that sounds captured with the processes it started, unless
  its parent's capture already holds it, so each sound is taken once -- and silence while none of
  them sounds. Which processes sound is followed by the system's sessions on every output, as
  their streams are made and started; a process is the application's when it or a live ancestor
  runs one of its executables, by the question the host's scope asks of a window's process; a
  capture is kept for as long as its process runs, the process held open. Setting or clearing the
  scope moves the capture between the two, live.
- **The mix keeps the captures' own clock**: every packet placed by its timestamp on one
  timeline, a frame handed on as soon as every capture has filled it, a step in a capture's stamps
  left as silence of its length; a capture alone has the timeline follow it.
- The sound interface's bindings gain the sessions of an output and the capture of a process
  (`scripts/gen-wasapi-bindings.sh`).

### Measured
- **The system tells of a session as a process's stream is made and again as it starts**, and a
  session lives from the process's first stream to its exit; a capture opens in under half a
  millisecond; the capturing process is given sessions of its own wherever its targets play.
- **An output's own level and mute are behind a capture of a process**, and a program holding an
  output in exclusive mode is in no capture: the captures go on with silence.

### Checked
- Offline: the mix's placement and its steps, late frames, an empty room, a capture fallen behind
  and the choice of captures, each broken once and seen to fail.
- On the development machine, as the signed-in user and elevated, with test processes playing
  tones -- the application's executable, its child and grandchild running a helper's executable,
  and the application's executable copied to another folder: the three heard once each at their
  own level and the copy never; the mix 4 to 7 ms behind each process's own capture at the median;
  its frame count on the clock with its loop held up 50 ms every 2 s; the scope cleared and set
  again live. A session with a client is not run yet.
- **Found on the way, by the held-up loop**: a frame due during the hold-up went out as silence
  before the captures were read again, and a capture alone then moved the timeline back to the
  packet it read late -- a frame too many each time, which a guest's queue would have taken in.
  Such a frame now waits for the captures, and the timeline moves by the rounding to a mark
  alone.

## 2026-11-20 - W5.2: the application's window as the picture

### Built
- **A held guest sees the application alone**, on Windows ([05 §2, §7.4](05-host.md)): while the
  guests are held to an application, the stream shows the system's capture of its window in place
  of its output's picture -- the window at its place on a canvas the output's size, black around
  it, nothing scaled -- following the window in front while it is the application's, staying on
  the last one shown while another program is in front, and black while the application shows
  none. Its popups and menus are in the picture; the pointer comes from the output's duplication,
  as before. The stream is rebuilt as the scope is set or cleared and as the window goes to
  another output, never as the picture moves between the application's windows; one stream serves
  every seat, the owner's included, and a request for another output waits while the scope is
  set.
- **The conversion places a picture**: an offset on a larger target and black around it, in every
  layout and by both passes; a picture placed nowhere leaves the target black.
- **The capture of a window** in the capture crate, over the system's capture runtime, with
  bindings generated from the SDK (`scripts/gen-wgc-bindings.sh`); the two interfaces the
  platform declares for C++ alone are written by hand, one of them because its C form leaves out
  the object argument.

### Decided
- **A host showing an application runs as the signed-in user, elevated**
  ([impl-plan-windows.md](impl-plan-windows.md) W5): the system's capture of a window is served to
  the signed-in user's processes only -- the system account is refused it, and a thread of the
  system account acting as the user is refused it too. Elevated so its input reaches an
  application that runs elevated. The account is chosen as the host starts; the secure screens
  are not that host's.

### Measured
- As the signed-in user, unelevated or elevated, a window's capture took every picture; the
  border the system draws around a captured window goes when asked, with no access asked for.
- **The realtime GPU band is granted without the privilege on Windows 11 24H2**
  ([05 §3](05-host.md)): a process of the signed-in user, unelevated, is given the class and reads
  it back.

### Checked
- Offline: the window capture's handlers' answers and counts; on three GPUs, a placed picture
  against the same picture unplaced, sample for sample, in every layout each writes, computed
  and drawn; a window's capture as drawn and closed; a window of the test's own drawn at its
  place on black, and the canvas black after it. Each broken once and seen to fail.
- On the development machine, as the signed-in user, the host's own display path on NVIDIA's
  encoder and the stamped test applications: the game, then the client as it came in front, then
  the game, with no rebuild; every stamp valid, the game's 525 pictures all distinct and 9.7 ms
  from submit to converted at the median; the client's native menu in the picture; with another
  program in front, the picture stayed on the client and its stamps went on. A session with a
  client, AMD's and Intel's encoders, and a host started elevated by the service are not run yet.

## 2026-11-20 - W5.1 closed: a guest held to one application

### Built
- **The owner can hold every other guest to one application**, on Windows
  ([05 §7.4](05-host.md)): a list of executables by full path, a window the application's when the
  process of its root window runs one. A held guest's keys, pointer motion and pads go in only
  while the application is in front, its clicks and its wheel only over the application's windows;
  a release always goes in; the application leaving the front releases what the guest holds and
  puts its pads at rest; the Windows keys and what is typed under them, the task switcher's, the
  start menu's and the task manager's chords, Print Screen and the host's sound and media keys
  never go in. The owner is never held. A live setting of the host, and `lowlatd --scope PATH` at
  its start; the C interface comes with W5.4.
- **Asked as input arrives** rather than kept from the system's notice of a new foreground, which
  trails the change: 0.3 us for the window in front, 2 us for the one under the pointer; each
  process's answer kept while the host holds its handle.

### Fixed
- **A held guest's Alt+Tab opened the application's menu** ([05 §7.4](05-host.md)): with the Tab
  dropped, the Alt was let go alone, which the system takes as the window's menu key, and the
  window's menu loop took the keys after it. A key refused under Alt is followed by one keystroke
  of the system's unassigned virtual key.
- **A process that opened but could not be named was kept as not the application's** for as long
  as the host held its handle: a game whose anti-cheat hands out handles with fewer rights than
  asked for would have held every guest away from it. It is asked about again now.

### Checked
- Offline: the expander's seven checks and the judge's two, each broken once and seen to fail. On
  Windows the input, host, daemon and SDK crates' clippy and tests passed; on Linux the input, host
  and daemon crates' formatting, clippy and tests, but for the dual-stack check the virtual
  machine's network fails as before.
- On the development machine, the host's own input path of the system account in the console
  session, given a guest's and the owner's messages by a probe, against a test application and
  another program brought in front: keys, clicks and the wheel in while the application was in
  front and nowhere behind the other program; a key held across the change up at the guest's next
  pass; the Windows key and the switching chords dropped with the front unchanged; a click beside
  the application dropped; the owner and an unscoped guest unheld. The menu key above was found
  there, and the second run lost nothing.
- With a game under its anti-cheat, from the system account in the console session: its process
  opened and named in full and judged in front; keys through the batch input call reached it, and
  a lone Alt opened no menu there. **Every pointer move through the batch input call was refused
  while it ran, on the whole machine**, absolute and relative, whatever was in front; buttons went
  in, and the moves came back once it had exited ([05 §7](05-host.md)). Such a game takes a guest's
  pointer through the input driver's mouse alone, and the driver reaches it: with the driver
  installed, its keyboard's keys reached the game, its mouse's positions landed at the pixel asked
  and its buttons acted there.

## 2026-11-19 - The display driver no longer ends when a monitor leaves as it is given a swapchain

### Fixed
- **Unplugging a monitor right after a game left exclusive fullscreen on it ended the display
  driver's process**, seven times in eight on either GPU ([11 §1.8](11-drivers.md)). Leaving
  fullscreen sets a mode, and the system assigns the monitor a new swapchain on its own thread; the
  departure's unassignment came while that assignment was still making its device, found no
  worker and returned, the system deleted the swapchain, and the departure then stopped the worker
  the assignment had started, which deleted it again. An unassignment now waits for an assignment
  of the same monitor on another thread and stops the worker it started; a departing monitor
  refuses a swapchain assigned to it meanwhile; a worker whose swapchain the system has taken back
  already is stopped without deleting it. An assignment no longer waits for a worker that deletes,
  which needs a lock the system holds through the assignment.

### Checked
- **32 games ended in exclusive fullscreen and their monitors unplugged at once**, 16 on an AMD
  Radeon RX 9060 XT and 16 on an NVIDIA GeForce RTX 5060, over the fix's two builds: no swapchain
  deleted twice; the unassignment waited for the assignment in 23 of them; a game presenting with
  vsync on each GPU had its pictures throughout.

### Known
- **Once in those 32 a monitor plugged a few seconds after such an unplug got no swapchain from the
  system**, which then ended the driver's process for a swapchain timeout on it. The unplug before
  had caught an assignment and its unassignment in the same millisecond, and the new monitor had
  the old one's target. The driver's process had ended at every such unplug before, which cleared
  it; not yet chased.

## 2026-11-19 - The drivers in a folder of their own

### Changed
- **The Windows drivers and everything the brand file names moved from `crates/` to
  `drivers/`**: `brand`, `vdd`, `vdd-proto`, `vdd-ctl`, `hid` and `hid-proto`, each folder under
  its old name. The packages keep their names, so every `-p` and every dependency by name holds;
  lowlat's brand file is `drivers/brand/lowlat.brand` and the example's
  `drivers/brand/acme.brand` ([11 §1.10](11-drivers.md)). The folder sits beside `crates/`, its
  crates two levels below the root as before, which the brand file's path, the driver kit's and
  the crates' links to these documents are counted from. The scripts stay in `scripts/`.

### Checked
- **Both drivers built in release and linked against the kit**, as lowlat's own and under the
  example brand named by its new path, each found by the packaging scripts' own search with the
  brand's names; the old path is refused.
- **The bindings generators wrote the committed bindings again**, byte for byte but the line
  endings, into the drivers' new folders and nowhere else; every relative link under `drivers/`
  resolves, and the fuzz targets' manifest resolves the moved crates.

## 2026-11-19 - A company's own build of the input driver

### Added
- **The brand file names the Windows input driver too** ([11 §2.5](11-drivers.md), W4.4 in
  [impl-plan-windows.md](impl-plan-windows.md)): three keys of its own -- `input`, the device's
  name, and `input-control` and `input-container`, its two GUIDs -- beside the display's; its
  library, setup information, catalogue, hardware ID, service and log prefix derive from the same
  short name, `<id>_hid.dll` and `Root\<id>-hid`. The host built with the brand opens that input
  driver alone. A brand giving one GUID for two of its keys fails the build.

### Changed
- **`LOWLAT_BRAND` names the brand file**, which was `LOWLAT_VDD_BRAND`, and the brand files and
  their reader are a crate of their own, `crates/brand`, which both drivers' protocols take their
  names from.
- **The input driver's library is built as `vhid.dll`** and packaged under its brand's name,
  `lowlat_hid.dll` for lowlat's own as before; its package carries `package.json`, which its
  install and staging scripts read; `scripts/package-hid.sh` given no certificate leaves it
  unsigned, as the display's does. The setup information's sections no longer carry the
  project's name.

### Checked
- **lowlat's own input driver keeps every name and identifier it had** -- the files, the hardware
  ID, the service, the control interface, the devices' container -- pinned by a test; its setup
  information differs from the last only in its sections' names, and packages valid.
- **The example brand's input driver built, packaged and catalogued**, its setup information
  valid; no byte of its library, setup information, catalogue or names carries the project's
  name.
- **Live, installed by its script beside lowlat's display driver**: listed as "Acme Virtual Input"
  from "Acme" under `Root\acme-hid`, in a host process of its own, the brand's control interface
  registered and lowlat's nowhere; the script's `-Remove` left nothing of it.

## 2026-11-18 - A company's own build of the display driver

### Added
- **A brand file names the Windows display driver at build time** ([11 §1.10](11-drivers.md),
  W3.14 in [impl-plan-windows.md](impl-plan-windows.md)): `LOWLAT_VDD_BRAND` names a file giving
  the driver's short name, its provider's and adapter's names, its control interface and its
  monitors' container, and the EDID its monitors start from -- a dumped one, or the block
  generated with a maker, a product and a name of the company's. The driver's files, hardware ID,
  service, settings folder and log prefix derive from the short name, and the library, `lowlatd`
  and `lowlat-vdd` built with the same file open that driver and no other.
  `crates/vdd-proto/acme.brand` is one, with a dumped EDID in `acme.edid`. A brand sharing an
  identifier with lowlat's own, a key missing, unknown or given twice, or an EDID that is not
  valid fails the build.

### Changed
- **The display driver's library is built as `idd.dll`** and packaged under its brand's name,
  `lowlat_idd.dll` for lowlat's own as before. The package carries `package.json`, the names its
  files and its device take, which the install and staging scripts read; the setup information's
  sections no longer carry the project's name, and the settings file's first line names the
  adapter.
- **`scripts/package-vdd.sh` given no certificate leaves the package unsigned**, catalogued, for a
  company to sign the library and the catalogue with its own.

### Checked
- **lowlat's own build keeps every name and identifier it had** -- the files, the hardware ID, the
  service, the interfaces, the settings folder, the frame page's magic, and each monitor's EDID to
  the byte -- pinned by a test; its setup information differs from the last only in comments and
  section names, and packages valid.
- **The example brand built, packaged, catalogued and signed**, its setup information valid; no
  byte of its library, setup information or names carries the project's name, the signing
  certificate's own in the signatures aside. A brand reusing lowlat's control interface, or its
  EDID's maker and product, a misspelled key and an EDID one byte short each failed the build,
  saying why.
- **Live, beside lowlat's own driver on one machine**: the example installed from its package, its
  adapter listed as "Acme Virtual Display" from "Acme" in a host process of its own; a monitor
  held through a controller built with the brand came up at 2560x1440 as "Acme Display", maker
  and product its EDID's, and **a monitor of lowlat's own beside it**, both on one GPU and both
  handed their pictures for the 35 seconds they overlapped, each listed by its own controller
  alone; the install script's `-Remove` left nothing of the example.

## 2026-11-18 - The Windows host's GPU work at realtime priority

### Changed
- **`lowlatd`'s host puts its GPU work in the system's realtime band on Windows**
  ([05 §3](05-host.md), [02 §1](02-io-shell.md), W2.1 in [impl-plan-windows.md](impl-plan-windows.md)),
  once at start beside its high process class, so the conversion takes the GPU between a game's
  draws instead of waiting for its frame. The band asks for the base-priority privilege, which the
  system account holds; refused, the process's GPU work stays at normal priority and says so once.

### Checked
- **Live on an NVIDIA RTX 5060**, the host as the system account streaming a 2560x1440 display at
  120 to the library's demo, a game stand-in rendering on the same GPU, the builds taking turns:
  - in a window at 120 frames a second, 4.8 ms of GPU work each: the encode stage 5.3 to 7.7 ms at
    the median and 7.8 to 8.5 at the 99th percentile without the band, 3.4 and 3.6 to 3.7 with it;
    120 new pictures a second and the game at 120 either way.
  - in exclusive fullscreen, uncapped: at 213 frames a second of 4.6 ms, the 99th percentile 7.7 to
    7.8 ms without and 3.6 with, the game at 213.3 against 210.9; at about 870 frames a second of
    1 ms, over twenty minutes in turns of five, 7.7 to 8.3 without and 3.9 to 4.3 with, the game at
    867.6 against 856.8 on average.
- **The conversion alone under 200 draws a frame**: with the band the direct frame left a whole game
  frame behind -- 4.65 ms at the median under a 4.8 ms frame -- for 0.65; the high class bought
  nothing. On an AMD Radeon RX 9060 XT neither class moved it: the conversion ended with the game's
  frame.
- **The display driver's own device raised to the realtime band**, which the display class has
  offered since Windows 11 22H2, bought nothing in any of these, alone or beside the host's, and is
  not taken.

### Known
- **Under a game rendering about 870 frames a second in exclusive fullscreen on the host's display,
  the display sometimes hands over fewer new pictures**: as few as 65 a second over five seconds,
  108.6 over a five-minute run, with or without the band. Not this change's; not yet chased.

## 2026-11-17 - A duplicated desktop takes the host's conversion on AMD's GPUs too

### Changed
- **On Windows AMD's encoder is handed a duplicated desktop through the host's conversion at
  eight bits, as at ten** ([05 §2 and §3](05-host.md), W2.7 in
  [impl-plan-windows.md](impl-plan-windows.md)). The picture was copied as it was taken and the
  encoder converted the copy in its own hardware; now the frame goes back once the conversion is
  queued, as for every other encoder. The copy, its one texture, the wait that kept the next take
  off while the encoder read it, and the display's count of pictures sent again from it are gone.
- **The host's own display read from its driver is still handed over as it is**, its buffer read
  in place and converted by the encoder: a display opened for that is opened on the driver's
  frames and on nothing else.

### Checked
- **A copy against the conversion on four AMD GPUs**, from queued to output at 1920x1080 and
  2560x1440, H.264, a picture every sixtieth of a second, 360 each: a Ryzen 7 5800U 5.52 and
  8.67 ms copied, 4.78 and 7.76 converted; the development machine's integrated GPU 4.76 and
  6.98, 4.37 and 6.67; a Radeon 780M 2.30 and 3.48, 2.14 and 3.22; a Radeon RX 9060 XT 2.20 and
  2.93, 2.12 and 2.89. The device's own time for the copy and for the conversion: 0.46 and 0.48 ms
  at 1920x1080 on the first, 0.49 and 0.55 on the second, 0.14 and 0.15 on the third, 0.03 and
  0.02 on the fourth.
- **Live, a display redrawn every refresh**, the library's demo as the guest, forty seconds a
  run, the builds taking turns:
  - **The 5800U laptop's 2880x1800 panel at 90**: copied, 79.3 and 79.8 new pictures a second and
    0.5 to 0.6 sent again, the encode 12.1 to 12.2 ms at the median and 13.4 to 13.7 at the 99th
    percentile, each picture at the encoder 5.6 to 5.8 ms after its composition; converted, 89.9
    and 89.9 and none again, 11.0 and 11.7, 0.4 ms.
  - **The development machine's integrated GPU, a 2880x1800 display at 120**: copied, 105 to 113
    and 3 to 6 again, the encode 8.3 to 8.7 ms; converted, 116 to 120 and none to 3 again, 8.2 to
    8.3. Its 1920x1080 monitor at 60: 60 either way, the encode 4.19 ms copied and 4.0 converted.
  - **A Radeon RX 9060 XT at 2560x1440, 2880x1800 and 3840x2160 at 120**: every picture either
    way, the encode 2.7 ms for H.264 and 2.1 for HEVC at 2560x1440, 5.3 and 3.9 at 3840x2160, each
    picture at the encoder 0.27 ms after its composition copied or converted. At the highest
    quality setting, HEVC at 2560x1440 and an encode of 7.7 ms: every picture either way, at the
    encoder 1.6 ms after its composition at the 95th percentile copied and 0.36 converted -- and
    with the frame held through the encode, as before 2026-11-15, 86 new pictures a second and 10
    again.
  - **An encode that cannot keep the display's pace**, the integrated GPU at 3840x2160 and 120:
    copied, 70 new pictures a second, 14.1 ms from submit to collected after 4.6 waiting for the
    encoder; converted, 86 to 89 new and 11 to 13 again, 16.8 to 17.1 ms and 26 to 28 at the 99th
    percentile.
- **The hardware checks on the integrated GPU and on the RX 9060 XT**: the desktop at its
  display's pace through the conversion at eight and ten bits, 240 units each and none late; the
  host's own display read in place from its driver as the system account, no picture half
  written on time and 19 of 20 caught with each unit handed over 30 ms late; an encode longer
  than a refresh through the conversion, 6 of 240 waits finding nothing new.
- The workspace's tests pass on Windows -- one check of a port's reclaim failed in one run of
  the whole and passed alone and in the next. On Linux, where the change compiles nothing new,
  the host's and the drivers' crates pass all but one check that needs a localhost answering on
  both families, which the machine they ran on lacks.

### Known
- **Two AMD GPUs on different driver packages cannot both encode in one process**, found while
  measuring on a machine with an RX 9060 XT beside a Ryzen's integrated GPU: the runtime of
  whichever GPU was used first serves the process for good and refuses the other's encoder, so a
  guest's move to a display of the other GPU fails and the stream stays on the display it began
  on, until the host starts again. Each GPU's own runtime, loaded by its place in that GPU's
  driver, encoded for both in one process in a probe. Not changed here.
- **Where a frame could have stayed held the conversion costs what the copy did**: on the
  integrated GPU's 1920x1080 monitor at 60 the encode is 4.0 ms, where it was 3.55 held and 4.19
  copied.
- **A duplicated desktop's chroma on an AMD GPU is the host's conversion's now**, as on every
  other GPU, where it was the encoder's own: the two differ at sharp colour edges.
- Past the encoder's pace about an eighth of the encodes are a picture sent again.
- **On an older integrated GPU the encoder's own conversion is a pass on the GPU, by its own
  report, and dearer than the host's**: on the 5800U the captured picture handed over as it is
  took 5.3 ms at 1920x1080 against 4.8 converted first. Its own display read from its driver
  still takes the encoder's.
- The check of an encode longer than a refresh needs thirty waits in a row to find a new picture
  before it starts, and on the development machine as it stands -- the RX 9060 XT the primary,
  the display driver on the integrated GPU -- it did not get them in most runs, with this change
  and without it; it passed once each way.
- Not run: a live session on the Radeon 780M.

## 2026-11-17 - AMD's runtime headers at their latest release

### Changed
- **The headers carried for AMD's runtime are its v1.5.3**, from v1.5.0, and the library asks a
  runtime for up to that version ([PROVENANCE](../third_party/amf/PROVENANCE.md)). Between the two
  the carried headers gained interfaces derived from the surface, the buffer and the context, a
  colour-matrix property on the decoder, a surface format, and the Windows order of two entries
  of the component's C table; one encoder property changed its name. Nothing the library calls
  moved and no name it writes changed.

### Checked
- Each of the 25 files is upstream's blob at the tag; they compile as C and as C++; every slot
  the library asserts was read from both sets of headers, and the two entries that changed places
  are among those it never calls.
- **On a runtime of 1.5.3**, a Radeon RX 9060 XT's: both decoders and both encoders build and
  each codes a keyframe; the encoder's ten round trips, worst luma 76 dB for H.264, 93 for HEVC
  and 76 at ten bits, the captured picture against BT.709 at 48; the decode suites, 56 clip runs
  and none wrong; nothing allocated per picture; the quality and the frame-rate moves.
- **On a runtime of 1.5.2**, a Radeon 780M's, asked for 1.5.2 where it was asked for 1.5.0: both
  decoders and both encoders build, and the ten round trips pass.

### Known
- **On the Radeon 780M the check that a moved frame rate spends its share fails for HEVC at 240
  a second**, 1.03 of its share against 0.77 at the rate it was built at, with the library built
  against the old version and the new alike: the part's, never run there before, and not this
  change's.
- A runtime older than the headers is asked for its own version, as before.

## 2026-11-16 - The timer resolution kept out of sight on Windows 11

### Changed
- **On Windows each raise of the timer resolution also asks the system to keep honouring it
  while the process is out of sight** ([02 §2](02-io-shell.md)), in every library handle and in
  `lowlatd`. Windows 11 drops a raised resolution for a process whose window is minimized, and
  for one with no window of its own while the program that started it is not in front, and every
  wait that is not a high-resolution timer then ends on the default tick again. The ask is the
  process's power-throttling state, which a set replaces whole: it is read first and only the
  timer's mechanism added, so what the application chose for itself stays. It is never
  withdrawn. Windows 10 drops nothing, and there nothing is set.

### Checked
- A host started through the library with its defaults -- no guest, no display plugged -- in a
  program timing 1 ms waits back to back for 60 s (an object wait, a sleep, an address wait),
  the build before this and the build after taking turns, each second's median read:
  - **A window minimized 15 s in**, on the development machine (Windows 11 24H2) and a laptop
    (26H2): before, 15.3 to 16.0 ms in every second from the minimize to the end, three runs;
    after, 1.0 to 2.0 ms throughout, three runs.
  - **No window, or a hidden and a message-only window** -- `lowlatd`'s host has the two --
    started from a terminal in an editor on 24H2: before, 15.5 to 16.0 ms from 3 s after the
    start, in 52 to 57 of the 60 seconds of each of nine runs, with a notification icon added
    and in the high priority class alike, and 1 to 2 ms only while the editor was in front;
    after, 1.0 to 2.0 ms in every second of five runs.
  - **The same two as the system account in the console session, started by a service**, as
    `lowlatd`'s service starts its host: 1.0 to 2.0 ms throughout, before and after, another
    program in front. On 26H2, started under a console or by the task scheduler itself, the
    shell in front and nobody at the laptop: 1.0 to 2.0 ms throughout, before and after.
  - **Beside the minimized window, a 1x1 window kept on top at an alpha of 1 and repainted 16
    times a second** kept the resolution without the ask: 1.0 to 2.0 ms throughout, in three runs
    across the two machines, another program in front.
  - On Windows 10 19045, 2.0 ms in every second of every case, either build; the state cannot be
    read there, and the build after leaves it as it was.
- **The power-throttling state on 24H2 and 26H2**: a set naming the timer's mechanism alone took
  back an efficiency-mode choice made before it; read and merged, both stay. On Windows 10 the
  read and a set naming the timer's mechanism are both refused. The new check -- the raise opts
  out and keeps what the process chose -- fails against a set of the timer's mechanism alone and
  against no set at all.
- The workspace's tests pass on Windows, and the common crate's on Linux, where the change is
  comments alone.

### Known
- **The ask is never withdrawn**: once the library's last handle goes, the application's own
  timer requests are honoured out of sight as well, as on Windows 10.
- **What decides for a process with no window is not known**: on 24H2 it followed whether the
  program that started it was in front, and a process started by a service kept the resolution
  with another program in front. Not measured: 26H2 with another program in front of such a
  process, Windows 11 before 24H2, battery, power modes but Balanced (24H2) and Best performance
  (26H2), and runs past a minute.

## 2026-11-15 - AMD's encoder reads a copy taken with the picture

### Changed
- **On Windows the picture AMD's encoder reads at eight bits is copied as it is taken, and the
  duplication's frame goes back at once** ([05 §2](05-host.md), W2.7 in
  [impl-plan-windows.md](impl-plan-windows.md)). It was held through the encode and copied as it
  went back, and while a frame is held the system does not write the next composition: after an
  encode as long as a refresh, the wait that followed found nothing new and the loop encoded the
  picture before again. The copy is the device's work ahead of the encode, which waits for it.
  While the encoder reads the copy, the wait still takes nothing and declares no present.
- The display's report counts the pictures sent again among those taken.

### Fixed
- **A third of what AMD's encoder made could be the picture before, again**, wherever its encode
  took about a refresh or longer: on an AMD laptop on Windows 11, its 90 Hz panel at 2880x1800
  and an encode of 11.7 ms, 42.7 new pictures a second and 21.3 sent again; with the copy, 78.2
  and 0.7, and the library's demo presented 78 a second where it had 57.

### Checked
- On the development machine on Windows 11 24H2, AMD's integrated GPU beside the 120 Hz primary
  on NVIDIA's, with content every refresh: a 2880x1800 virtual display at 120, 59.5 new pictures
  a second and 37.8 sent again held, 103.8 and 5.9 copied, the demo presenting 110 a second where
  it had 80; at 90, 59.9 and 29.5 held, 90.0 and none copied. Waiting a refresh more for the
  composition held back, the alternative compared, ended the second encodes but kept 58 to 60 new
  pictures a second.
- The copy on the device: 0.6 ms at the median and 2.0 at the 99th percentile at 2880x1800 on
  the development machine, 1.1 and 2.3 on the laptop, 0.3 to 0.4 at 1920x1080.
- A physical 1920x1080 display at 60 on the same GPU: nothing sent again with the copy or
  without it, submit to collected 4.16 ms at the median against 3.52. Sparse changes at 120: the
  medians unchanged, the 99th percentile of submit to collected 10.5 ms against 9.8.
- A new check -- an encode longer than a refresh, each unit handed over 12 ms late, at 120 with
  content every refresh -- found nothing new in 1 to 6 of 240 waits, three runs; against the
  frame held through the encode it failed, 120 and 121 of 240.
- NVIDIA's and Intel's encoders read the conversion and never held a frame, and read the same
  with the copy and without it: on the development machine's RTX 5060 and Arc A380, a 2560x1440
  virtual display at 120, every picture taken and the conversion unchanged, 0.05 to 0.07 ms and
  0.40 on the device.
- The workspace's tests pass on Windows, and on Linux all but two that need a localhost
  answering on both families, which the machine they ran on lacks.

### Known
- **The copy is in each picture's path**: the encode waits for it, 0.3 to 1.1 ms at the median
  by size and GPU, where a picture whose encode ended before the next composition lost nothing
  to the hold. Back to back on the laptop, the 99th percentile of submit to collected rose from
  13.5 ms to 17.7.
- **While the encoder is busy, a picture waits in the duplication**: taken 5.4 ms after its
  composition at the median on the laptop, against 0.2 held, where the composition itself waited
  for the encode instead.
- **Where every deadline skips a refresh -- a 60 Hz display beside the 120 Hz primary -- the
  deadlines can settle on the refresh between the display's compositions**, and then every
  picture is taken a refresh after its composition for the whole stream: 8.9 ms against 0.5, in
  2 of 14 runs, both with the copy. The deadlines keep a grid that a picture composed before its
  point does not move, so the copy is not what decides it.
- **Submit to collected moves between runs on NVIDIA's and Intel's encoders**, with the copy and
  without it: 2.5 to 5.4 ms at the median on the RTX 5060 at 2560x1440 and 120, and on the Arc
  A380 3.2 or 5.2, the 2 ms between inside Intel's own wait for the picture -- where the loop
  waited for 594 to 600 of every 600 pictures in flight either way. On the Arc it follows small
  pictures, and the video engine is as busy either way: the runtime notices the finished picture
  late ([09 §8](09-compatibility.md)).

## 2026-11-14 - The Windows frame loop on the composition wait

### Changed
- **On Windows a deadline that skips no refresh is waited for in the duplication's own wait**
  ([05 §2](05-host.md)), entered once the tick is done, not slept to: the wait returns as the
  composition lands, where the sleep and its spin ended just before. Its bound still counts
  from the deadline, so a composition landing late is not first taken for a present of the
  same picture. The host's own display read from its driver waits as before.
- **A deadline past a skipped refresh lands past its composition by a learned margin**: the
  99th percentile of how late the last 512 compositions landed against their refresh, counted
  at deadlines that skipped nothing, at least half a millisecond. It was half a millisecond
  always. Nothing is given back to wait for a later picture.
- **The deadlines take their phase from the primary display's refresh** (W2's pacing decision,
  [impl-plan-windows.md](impl-plan-windows.md)), the compositor's answer only where no primary
  is listed; the rate is still the lowest of the request, the mode and that answer.

### Fixed
- **A picture read in place and sent again after its frame went back came out black** -- the
  whole picture, flickering on every client -- with AMD's encoder on Windows 11 ([05 §2](05-host.md),
  W2.7 in [impl-plan-windows.md](impl-plan-windows.md)). A change still settling, the heartbeat
  and a joining guest's keyframe send the last picture again, and the frame had been given back
  as soon as the encoder was done; counted at ninety a second on an AMD laptop whose encode took
  longer than a refresh, 332 such sends in 600 pictures before this loop and 474 with it. The
  picture is now copied as its frame goes back and sent again from the copy, and while the
  encoder still reads in place the wait declares no present.

### Checked
- On Windows 11 26H2 with a 90 Hz panel, a copy of the loop around the duplication: every
  composition taken, 0.7 percent of a core where the sleep's spin cost 8.1, each picture in hand
  0.077 ms after its composition at the median and 0.188 at the 99th percentile, against 0.059
  and 0.735. At sixty a second, 21 of 1800 pictures a refresh old where the half millisecond
  left 105, the margin learned at 1.3 ms. Beside a 240 Hz virtual display, which the compositor
  reports as its clock while the panel is still composed at 90, the panel's pictures 0.075 ms
  after their composition at the median, where the deadlines on that clock took every one 1.9
  ms late; the virtual display's own, 0.149 at the 99th percentile, as before.
- Changes landing one at a time, 40 to 200 ms apart: none waits for the next, where giving the
  skipped refresh's picture back held one 186 ms.
- On Windows 10, a 120 Hz primary: every composition 0.034 ms after it at the median for 0.9
  percent of a core, against 7.9 with the spin; at sixty, the margin stays at its least.
- Three new checks -- the primary's refresh chosen, the margin learned from landings alone,
  late compositions past a skipped refresh waited out -- each broken once and seen to fail. The
  host's 229 tests and the capture crate's pass on Windows, and the host's on Linux.
- Live, the host on that laptop (AMD's encoder, 2880x1800 at about twelve milliseconds a
  picture, so some sixty pictures a second) and the library's demo on the LAN: the host's own
  processor time 7.3 to 9.5 percent of a core over 40 s where the loop before took 9.8 to 11.2,
  the demo's latency 3.6 ms and nothing lost. With the copy, no picture went black over 45 s of
  the demo and 13 minutes of an established client, 1963 pictures sent again from the copy and
  one refused for want of one.

### Known
- **Where every deadline skips a refresh** -- sixty of 120 -- no picture lands at a deadline
  that skipped nothing, so the margin stays at its least, as before.
- **A picture sent again from the copy is still an encode**: held through an encode longer than
  a refresh, the frame leaves the system's next composition waiting until it goes back, so the
  wait finds nothing new yet and the loop sends the last picture again.
- **Not measured**: a physical display faster than the primary on Windows 11, which may be
  composed at its own rate; the host's own display read from its driver.

## 2026-11-14 - The Windows loop's deadline, a timer on its port

### Changed
- **On Windows the network loop's deadline is a high-resolution timer tied to its completion
  port** ([02 §2, §6](02-io-shell.md)), for the datagram loop and the relay's stream alike, in
  place of the port's own timeout. That timeout ends on the system's tick -- about 15.6 ms
  until the process raises the timer resolution, and up to a millisecond early once it has --
  so the loop's deadlines hung on the request each library handle makes for its process, and
  on the system honouring it. The timer keeps its own time: the system queues an entry on the
  port when it fires, through a wait completion packet, whose three calls are found at run
  time. Where they or the timer are missing the port's own timeout stands as before, said
  once. **The raised resolution stays**, in each library handle and in `lowlatd`, for every
  wait that is not the loop's: an address wait's timeout, an object wait's, and the waits
  inside the system's and the vendors' libraries still end on the tick.
- The soak no longer raises the timer resolution.
- **On Windows the precise sleep spins the last 1.1 ms, not the last 100 us**
  ([02 §2](02-io-shell.md)). The system's sleep is the same kind of timer and fires on the
  system clock's first tick after it is due, up to a millisecond late, so the shorter spin was
  seldom reached and the landing was the timer's own: a sleep begun anywhere in a tick landed
  0.40 ms late at the median and 0.92 at the 99th percentile, the resolution raised or not,
  which on a host is where each frame's tick landed. It now lands 0.3 us late at the median
  and under 25 at the 99th percentile (35 to 79 on a laptop on battery), for 0.53 to 0.63 ms
  of spin a sleep: 3.2 to 3.8 percent of a core at sixty frames a second. Other platforms keep
  100 us. The port walk's pause between binds takes the plain sleep, being a delay and not a
  deadline.

### Checked
- On Windows 10 19045, the development machine, whose clock already ran at a millisecond for
  some other program. With nothing raised, a port's timeout, an address wait's, an event's and
  a plain sleep asked for 1 to 10 ms each lasted 12 to 16 ms; the timer -- alone, beside an
  event, or on the port -- landed 0 to 1 ms after its time, 0.4 at the median, never before
  it, and the same with the resolution raised.
- At the system clock's default 15.6 ms, on a two-core laptop on Windows 10 19044 on battery
  where nothing else raised it: the loop's wait landed 39 to 538 us late at the median by its
  length and up to 2.3 ms at the 99th percentile, never before its time, and the four new
  checks pass. The soak there is bound by the processor and read the same before and after:
  1 934 to 2 069 messages a second before, 1 869 to 2 049 after, none lost.
- An idle session's acknowledgements, 30 ms apart by the protocol: 30.09 ms at the median and
  30.98 at the 95th percentile on the timer with nothing raised, no pass in 199 waking for
  nothing; on the port's own timeout, 32.07 with nothing raised and 30.09 raised, 3 to 5 passes
  in about 200 waking early.
- Setting a tied timer again costs 265 ns; the cancel, the set and the tie 820; asking an empty
  port 227. A posted entry reaches the parked loop in 4 us at the median with the timer armed
  or not. The soak reads the same before and after: 32 600 messages in 5 s, none lost, 7 or 8
  timeout wakes a second.
- Four new checks -- a quiet wait ends on its deadline, on the socket and on the stream; a
  deadline moved sooner is met; one that passed unseen does not end the next wait -- each
  broken once and seen to fail. The net crate's 81 tests, its soak, its stream tests and the
  browser-shell pair pass, and the client's, the hermetic sessions and the relay over a stream
  among them.
- The precise sleep through its own function, sixty sleeps of 16.667 ms each begun at a
  different point of the tick: 0.4 us late at the median and 0.8 at worst; with the margin put
  back to 100 us, 455 at the median, and its two new checks fail. Margins either side of the
  tick, 150 sleeps each: at 0.9 ms the 99th percentile is 95 to 150 us late, at 1.0 ms 4 to
  31, from 1.05 ms up under 25. The windowing toolkit's precise sleep, which waits a
  millisecond at a time on an ordinary timer and needs the resolution raised, lands as well
  with 2 ms of spin, 8.9 percent of a core, and 0.1 to 0.6 ms late at the 99th percentile with
  1 ms.
- The same sixty sleeps on a two-core laptop on Windows 10 19044, three times each: on
  battery, its clock at the default 15.6 ms, 1.4 to 1.6 us late at the median and 35 to 79 at
  the 99th percentile; on mains power at its best-performance setting, 0.2 and 0.7 to 1.6.

### Known
- **Measured on Windows 11 since** (*corrected 2026-11-15*; it said not measured, and that
  Windows 11 may leave a process's raised resolution unhonoured while its windows are hidden).
  The loop's wait does not lean on the resolution: on 24H2, 0.22 ms late at the median for a
  1.3 ms wait, 0.50 for 5 ms and 0.31 for 16.7, at most 0.57 at the 99th percentile, never
  early, raised or not, as on 26H2. **The raised resolution is dropped for a process whose
  window is minimized**, 3 s after its start or at the minimize -- 1 ms waits then last 15 to 16
  ms, on 26H2 -- which reaches the waits that are not the loop's in an application hosting the
  library. A process whose windows are hidden or message-only kept it, for the 24 to 27 s
  measured on 26H2 and for every minute-long run of the host's own process on 24H2. *Corrected
  2026-11-16*: not always -- on 24H2 such a process, and one with no window at all, lost it 3 s
  after its start while the program that started it was not in front; each raise now asks for it
  to be kept (the entry of that day).
- **Quiet waits back to back, each begun on a tick, are the timer's worst case**: 5 ms waits
  end at 6.0, where the port's timeout with the resolution raised ended them at 5.0.
- **The precise sleep's spin costs in proportion to the frame rate**: by the figure above,
  about 7 percent of a core at 120 frames a second, which was not measured.
- **On battery the spin does not cover every landing**: on that laptop one sleep in 180
  landed 2.1 ms late, and the loop's own timer reached 2.3 ms late at the 99th percentile.

## 2026-11-13 - The web client through a relay

### Added
- **`examples/web-client` reaches a host through a TURN relay.** It takes its ICE servers from
  `ice-servers.json` beside the page when the file is there -- the `{ "iceServers": [...] }` a
  TURN service's credential call returns -- else one public reflexive server; git ignores the
  file, which holds credentials. With the **relay** box ticked the session goes through a relay
  alone, its candidates sent to the host flagged as reflexive ones; unticked, the browser gets
  the file's reflexive servers alone -- offered both, Chrome once moved a running direct session
  (26 ms) onto a relay pair (71 ms). The status line names the path in use (`via relay/udp`,
  `prflx`, ...).

### Fixed
- **A stock host's H.264 decoded four pictures late in Chrome**: its sequence set has picture
  order counts of type 2, so output order is decode order, but no bitstream restriction, and the
  browser's decoder held pictures to the level's worst case -- 120-130 ms of decode at 30 frames
  a second, 300-400 ms on an idle desktop. The page now adds the restriction (no reordering, a
  buffer of the reference count) to such a set before decoding (`src/reorder.ts`): 0.3 ms at the
  same 32 frames a second. A set that states its depth, ours among them, passes untouched, as
  does any set of another order-count type, which may reorder.
- **Firefox kept none of the host's reflexive candidates**: the page wrote the line without a
  related address, which Firefox requires and drops it silently without. Behind its own
  translation a host's reflexive address is its only reachable one, so Firefox never checked a
  working pair. The line now carries `raddr 0.0.0.0 rport 0`.
- **A failure before the session opens no longer ends the attempt.** Through a relay the
  host's private address fails at once, the relay refusing it, and the host's reflexive
  candidates can follow its readiness marker; Chrome reported the connection failed at about
  500 ms and connected when they arrived, by which time the page had given up. The
  five-second deadline still ends an attempt that never opens.

### Checked
- Against a stock Windows host across the internet (ping 23 ms), Chrome: direct 69 s at
  1080p 32 fps, ~11 Mbit/s, rtt 23 ms; relay only through a public TURN service over UDP,
  connected in 1.7-2.1 s after an early failure each time, rtt 69-98 ms, 33 s at a 5 Mbit/s
  request with control messages steady.
- Firefox: relayed candidates gathered over UDP, TCP and TLS, the relayed pair checked in
  73 ms; the session does not open (below).
- The rewrite over every access unit of the H.264 decoder fixtures: the two NVENC streams of
  type 2 with no restriction rewritten (one with a hypothetical reference decoder block, read
  through), every other untouched -- B-frames, field coding, scaling lists, slices, AMD's --
  among them an NVENC stream with B-frames whose set states no depth either (type 0), which a
  rewrite without the type check would have broken; read back by an independent parser, as
  were a set given usability information it lacked and the stock host's set. Direct after the change: 20 s, `via prflx` throughout, decode 0.3 ms.

### Known
- **Firefox does not open a session with a stock Windows host**, directly or relayed. That
  host sends its second handshake flight in three datagrams, each only after a datagram from
  the browser; Chrome's own retransmissions draw the rest out (two round trips), while Firefox
  waits once the first piece is in. Captured: nothing in either direction for 34 s after it.
- **Through the relay, the default 30 Mbit/s request ended the session three times in 7-20 s**
  on control-channel silence while the picture still arrived, the rtt rising 75 -> 102 ms and
  the frame rate halving: the host queues its control messages behind a picture backlog the
  relayed path does not drain. 5 Mbit/s held.

## 2026-11-12 - The pace a guest was told, sent back, is not a rate asked

### Fixed
- **Moving the capture from a slower output back to a faster one no longer leaves the stream at
  the slower one's rate**: a stock client sends its whole description of the stream with any
  one change, the pace it was last told in it. With 120 asked and the capture on a 60 Hz
  output the guest is told 60; its request to capture the 120 Hz output carried that 60, was
  taken as a rate asked (`guest 1 changed the stream, fps=60`), and the stream ran at 60 on the
  120 Hz output until the daemon restarted. For the same reason any change made from the panel
  turned "the display's own" into a fixed figure. A rate equal to the pace reported now leaves
  the rate asked as it stands.

### Checked
- Seen twice in the log of a stock client moving HDMI-A-1 (120 Hz) -> DP-1 (60 Hz) and back,
  NVIDIA 615.78.08, Plasma 6.8.2. The unit test covers the rule.
- The same move with the fix, a stock client: 60 on DP-1, then `pacing at 120 fps, display=120
  asked=the display` back on HDMI-A-1, frames 8.33 ms apart, and no change of the stream
  logged for either message.

### Known
- A guest that picks the pace it is already at while a higher rate stands asked keeps the
  higher one asked: nothing in the message tells that from the panel repeating itself.

## 2026-11-12 - A reflexive server that did not resolve at start is asked again

### Fixed
- **A host started before the machine has a resolver no longer runs without reflexive
  servers**: on one boot both default names failed to resolve as `lowlatd` started, although
  the unit is ordered after `network-online.target`; each was skipped for good, and the host
  offered no reflexive candidate until it was restarted. A name that fails is now kept and
  asked again by a thread of its own, after a second and then doubling to a minute, until
  each has resolved or the list holds its four. The seam's list is shared
  (`Admission::servers`), so an attempt begun after an address arrives asks it; an attempt
  already running keeps the copy it began with.

### Checked
- Unit tests only: the schedule, that a resolved name is not asked again, that a full list
  ends the asking, and that the seam sees what was added.

### Known
- Not yet run on a boot where the names fail. On the boot it was written after, they
  resolved at the first try.
- Embedders reach the list through `Admission::servers`; the C boundary (`crates/sdk`) still
  refuses a name that does not resolve and has no retry.

## 2026-11-12 - The demo builds on Windows again, with no Vulkan there

### Fixed
- **The demo's Windows build no longer stops at its toolkit**: since the 2026-11-10 entry the
  toolkit's Vulkan renderer imports Linux's descriptors, through a POSIX header the Windows C
  runtime does not have, and the Windows build compiled that renderer as well.

### Changed
- **On Windows the demo draws through Direct3D alone**: the toolkit's Windows build leaves the
  Vulkan renderer out, so `LOWLAT_GFX=vk` there draws planes through the toolkit's default,
  Direct3D 11.

### Checked
- The toolkit's Windows build: no warning, and no Vulkan symbol in its library. The demo built
  against it and the client-only static library, and started with no peer it named that library
  (`features=0x2`) and left with 2, as the continuous integration's demo step expects.

## 2026-11-12 - A guest's mode request is honoured on Plasma 6.7

### Fixed
- **A guest's request for a size is no longer refused on KDE Plasma 6.7** ([09 §6](09-compatibility.md)):
  KWin 6.7.5 announces no `kde_output_device_v2` global, only `kde_output_device_registry_v2`
  (version 23 there), which hands each output out by an event. The session helper bound only
  the globals, so it knew no output and every request ended in "the session has no HDMI-A-1".
  It now binds the list as well, at version 21, the lowest the list accepts; a compositor
  that still announces each output is asked as before.

### Checked
- Plasma 6.7.5 on Wayland, NVIDIA 615.71.09, a 3840x2160 output at 119.88 Hz: by hand to
  1920x1080 and back, applied in 15 ms and 13 ms, the refresh kept; from a stock client to
  1920x1080, 2560x1440 and 3840x2160, each set; 1920x1200, which the output does not list,
  refused with that reason.
- Plasma 6.3.6 on Wayland, whose KWin announces each output and no list, on an Intel Broadwell
  laptop: the same build to 1920x1080, 1440x900 and back to 2560x1440, applied in 27 to 109 ms,
  a quarter turn and back in 36 and 34 ms, and 1920x1200 refused with that reason. The
  workspace's checks and tests pass with the change.

### Known
- A turn through the list has not been run.

## 2026-11-11 - The vendor's decoder on Linux comes back from a decode that never finishes

### Fixed
- **A stream on the vendor's decoder no longer freezes for good on Linux** ([10 §5.1](10-client.md)):
  a picture whose decode never finished -- the decoder's status for it in progress forever, its
  engine idle, nothing failing, seen on driver 615.71 after a thousand to 170,000 pictures in
  either of the decoder's modes -- left the decode thread waiting forever. Each wait now has a
  bound of 500 ms; past it the decoder is given up and built again in a fresh context, a
  keyframe asked: the picture holds for about three quarters of a second and the stream goes
  on. This closes the 2026-11-10 entry's Known item.
- **Ending such a connection returns, and a new attempt on the handle begins**: the end joined the
  decode thread that waited forever, and a new attempt was refused as one still hosting.

### Changed
- On Linux the vendor's decoder runs in a context kept for its device, never destroyed, and the
  primary context is held once for the process's life. A wedged context is retired and kept,
  about 220 MiB at 2560x1440 each; past four in a process the vendor's decoder fails to open.

### Checked
- A stream held on purpose at a word nothing writes, by planes and to a device allocation: the
  take fails as a lost device after 500 ms, the teardown takes microseconds, the allocation the
  stuck copy was to write is freed in 75 us, and the clip then decodes bit for bit in a fresh
  context. With the old wait the test never ends.
- While one context is stuck, destroying any other context never returns, the primary context's
  last reference included, while memory, decoders and new contexts are made and freed as ever:
  measured, and why no context is destroyed.
- The bounded wait against the old, per picture at 2560x1440 and 120 a second, two rounds a
  route: the median within 16 us, the 95th percentile the same or lower.
- Live against an established host by handle through GL, 120 pictures a second: four decodes
  that never finished in 21 minutes, at 124, 391, 1112 and 1245 s. The first three were each
  given up after 500 ms and the decoder built again in a fresh context 212 to 279 ms later, at
  the keyframe, the picture holding 725 to 800 ms before 120 a second again; the fourth reached
  the cap, the stream ended as a decoder failure, and the demo exited at once, four stuck
  contexts in its process.
- On driver 620.70, against a second host, by handle: H.264 for 25 minutes and HEVC at eight
  and ten bits and at full chroma at eight and ten for five minutes each, 326,000 pictures at 120
  a second, not one decode left unfinished, where on 615.71 the same day one in about 66,000
  was. Every committed clip still decodes bit for bit in both modes, and the stall test passes.

### Known
- The mapped mode, taken for full chroma and by drivers without the newer entry points, still
  waits in the decoder's own map with no bound; on 620.70 its 70,000 pictures of full chroma
  never stopped.
- On Windows the decoder runs in the primary context, and a wedge there is reported as a lost
  device to the platform's own path; none has been seen there.

## 2026-11-10 - The demo's window opens on the primary monitor

### Fixed
- **On Linux the demo's window opens centred on the primary monitor**, or the first where none is
  primary: the toolkit centred it on the whole screen, so with two monitors side by side it opened
  straddling both. Where the screen's monitors cannot be asked it centres on the screen as before.

### Checked
- Two monitors side by side, 2560x1440 primary at the left and 1920x1080 at its right: the
  1280x720 default frame at 640,360, where it was at 1600,360.

## 2026-11-10 - The open decoder lends its own surface by handle; the demo's Vulkan imports both kinds

### Added
- **The open decoder hands its decoded surface out by handle on Linux** ([10 §4](10-client.md),
  [06 §11](06-api.md), minor 38): a kernel buffer descriptor with its layout modifier, the whole
  buffer's size and each plane's offset and pitch, and the render node it is on -- nothing copied,
  where the read-back cost a millisecond or more a picture. The surface is held by the queue slot
  its picture is published in until that slot is filled again, and never decoded into meanwhile:
  a picture-buffer slot reused while its surface is lent decodes into a spare, at most four made,
  none for a session of planes. Half chroma; full chroma is still read back.
- **The demo's toolkit draws handles through Vulkan** (`LOWLAT_GFX=vk`): the vendor decoder's
  descriptor as a buffer and the open decoder's buffer a plane at a time as an image, each
  import told the whole buffer; it starts on the GPU `LOWLAT_GFX_DEVICE` names, moves to the GPU a
  picture names where it cannot import that picture, and asks for planes where it cannot anywhere.
  It keeps 24 imports: one decoder lends 22 surfaces at most and a committed clip cycles through
  five to nine with four held; with the eight its other renderers keep, a stream of nine would
  import every picture again.

### Changed
- **Asking for handles with no decoder named takes the vendor's decoder first, then the first
  render node whose open decoder lends** ([10 §5.1](10-client.md)); it took the vendor's or
  nothing. The open decoder's listing rows say whether they hand out a handle.
- **An application that asks for handles on an open decoder's row gets the buffer kind** from
  this minor on, where it got planes before.

### Checked
- Before the build, on the three GPUs here: the integrated AMD part's linear buffers imported
  into Vulkan a plane at a time bit for bit on all three vendors' drivers, the discrete Intel
  part's tiled ones on Intel's alone, refused at the format query by the other two; one driver
  lost its device on a chroma plane whose import was told the plane's own size, and read it bit
  for bit told the whole buffer. Both decoders decode every committed clip bit for bit into
  surfaces made after their context.
- Every committed half-chroma clip on both decoders with every picture lent and four held:
  bit for bit, no held surface written, at most three spares made; with the spares taken out the
  check fails on a held surface written. Nothing allocated per picture by either route; shown
  failing with one allocation put in. The queue's slot holds its lent surface's descriptor open
  while the application holds the picture and hands the lease back once, at its next filling.
- The toolkit's Vulkan renderer on the NVIDIA GPU draws the AMD part's buffer and a vendor
  allocation, at eight and ten bits, to the colours its own conversion makes of them, read back
  from the window (each quadrant within half a level); it refuses the Intel part's tiled buffer
  at the check. With a plane's offset moved, the check fails.
- The Linux bar: ASCII, formatting, the dependency policy, the workspace's lints and tests, the
  header regenerated.

- Live against an established host, ten minutes each way, H.264 at up to 120 pictures a second
  ([impl-plan-client C12](impl-plan-client.md)): the AMD part's lent surface imported through the
  demo's Vulkan on the NVIDIA GPU reached its acquire in 2.29 ms at the median and 2.51 at the 99th
  percentile, against 4.11 and 4.63 by planes, whose read-back was 1.98 ms; to the present 3.03 and
  4.03 against 4.70 and 5.25. The vendor's descriptor through Vulkan, new with this change: 0.78
  and 0.86 to acquire, 1.07 and 1.21 to present. No skip, memory flat; the Intel part's buffer
  followed to its GPU, found no context there, and the demo asked for planes, as designed.

### Known
- **The vendor's decoder stops after seconds to a minute, by planes and by handle, through GL and
  Vulkan alike, on this machine's driver**: its decode thread waits forever on the decoder's own
  completion in the mode that decodes into surfaces of its own, and the stream freezes. The tree
  before this change does it too; one ten-minute leg by handle through Vulkan ran clean.

### Not run
- The Intel part's buffer drawn anywhere: Mesa's Vulkan drivers present nothing in this machine's
  desktop session, whose compositor runs on the NVIDIA GPU, so the demo asks for planes there.

## 2026-11-09 - Intel's older video runtime is no longer opened

### Fixed
- **Listing the decoders no longer ends the process on a machine whose Intel install mixes two
  driver packages** ([10 SEC5.2](10-client.md)): there the older runtime's first decoder build
  faulted inside the vendor's code, through Direct3D 11 and through Direct3D 9 alike, and an
  application listing the decoders at its start crashed at launch.

### Changed
- **Intel's older runtime is no longer opened**: a part the current runtime does not reach has no
  Intel row -- its slot says the runtime is not on the machine, and the `MFX [Intel]` label is
  gone -- and decodes through the system's interface, which the automatic order already chose
  there and which decoded no slower than the older runtime on the same GPU.

### Checked
- On the machine that crashed (an i5-6500T's HD 530, two Intel driver packages), before the
  change: the older runtime opened every way, each in a process of its own -- Direct3D 11,
  Direct3D 9 and either, by both ways of starting a session -- crashed in all six at the first
  decoder build; the same runtime layout on a 2015 laptop decoded the committed clip bit for bit
  through all six.
- After: on the 2015 laptop the decoder table gives the system's interface on its Intel GPU (H.264
  and HEVC at both depths, by handle) and the vendor slot saying the runtime is not on the
  machine. On the Arc A380, Intel's decoder as before: every clip bit for bit by planes and
  through the textures in the readers' order, nothing allocated per unit, the client's queue
  whole. The Windows workspace's lints; the changed crates' tests; the header regenerated, one
  line of its label list. On Linux the workspace's ASCII and formatting and the SDK's lints and
  header test; one SDK test, which needs a localhost answering on both address families, fails
  there with and without this change.

### Not run
- The crashing machine with this build, and the 2012 laptop whose Intel row never appeared; macOS,
  untouched but for the header's comment.

## 2026-11-07 - The host's own display in an empty room; the tray offers no 240

### Fixed
- **The host's own display comes back within a second of its driver, however long since the
  last guest left** ([11 §1.8](11-drivers.md)): a room left empty after a stream never looked at
  the display, so a driver updated with nobody connected, after somebody had been, left it
  unplugged until the next guest arrived.

### Changed
- **The tray's frame rates are the display's own and 30, 60, 120 and 144 a second**: 240, which
  the host's own display no longer lists, would plug it again.

## 2026-11-04 - The demo draws nothing unseen, and less behind other windows

### Changed
- **A window nobody can see draws nothing**: minimized or hidden, the demo went on drawing at the
  pictures' rate, at the same cost to the GPU as a window on the screen. The picture on the screen
  stays held and the newest is taken when the window comes back; what it passed over is not counted
  as skipped.
- **Behind other windows a picture is waited for 100 ms, not 20**, so a still stream's picture is
  drawn again ten times a second, not fifty. A new picture ends the wait at once.

### Checked
- Without the library or a host, the toolkit drawing as the demo's loop does on the RTX 5060's
  monitor: at 120 pictures a second 120 draws a second shown, none minimized or hidden, and 120
  again after each; covered or cloaked it goes on. At one picture a second behind another window,
  48 draws a second to 10, the 3D engine 9.8 to 2.3 ms a second. The demo's files compile at their
  warnings with both Windows compilers.

### Not run
- A session, which takes a host; the window in front, whose wait is the 20 ms it was; Linux and
  macOS, whose answers to the two questions were read, not run.

## 2026-11-04 - The demo leaves the pointer alone from behind

### Fixed
- **A host leaving relative mode moved the pointer with the demo behind other windows**: the demo
  put it back where the host said whether its window was in front or not, taking it from whatever
  the user was doing. It does so only in front now, by `MTY_AppIsActive`. The toolkit's
  `MTY_AppCanWarpCursor`, asked as well, says whether a platform can warp at all: true on every
  desktop, with the window anywhere.

### Checked
- Behind another window the toolkit answers 1 and 0 to those two. The demo's input compiles at
  its warnings with both Windows compilers.

### Not run
- A host's pointer leaving relative mode with the demo in front and behind, which takes a host.

## 2026-11-04 - By handle across GPUs the demo stays flat

### Fixed
- **By handle on one GPU presenting to another's monitor the demo grew 0.5 KB a draw and its
  processor time climbed**, to most of a core in ten minutes at 120 draws a second
  ([10 §4.2](10-client.md)): the toolkit's Direct3D 11 device was thread-safe, and a thread-safe
  device presenting across GPUs grows with every view made and let go, which the toolkit's context
  does for its render target at every draw. The device is single-threaded now, a context being
  drawn from one thread ([PROVENANCE](../third_party/matoya/PROVENANCE.md)). Recorded on 2026-10-27
  as below the toolkit: the growth is, what feeds it was not.

### Measured
- **What grows**, without the library or a host, the AMD GPU drawing textures another device there
  writes to the RTX 5060's monitor at 120 draws a second. On a thread-safe device: the render
  target's view made at every draw 0.50 KB a draw, kept 0.00; with the planes opened at every draw
  as well, the toolkit before 2026-10-27, 14.29, and 13.85 with the view kept. On a single-threaded
  device: 0.00 with both made at every draw.
- **The climb is inside the present call**: PresentMon's time in it went from 0.48 to 2.32 ms in
  four and a half minutes at 120 draws a second, which is the climb in processor time, and stayed
  at 0.14 ms through the same minutes on the single-threaded device.

### Checked
- **Ten minutes side by side** in that arrangement: the toolkit as rebuilt held 98 MB and 5 to 6 %
  of a core at 120 draws a second throughout; as it was, it went from 99 to 130 MB and from 22 %
  of a core at two minutes to 83 % at ten, down to 95 draws a second at the end.
- **What the flag could have broken**: the context made again on another GPU 86 times across the
  three, as pictures that move make it, and the window resized 146 times on the AMD and the NVIDIA,
  a picture on the screen after each and the memory within what the toolkit before it did.
- The toolkit built from its makefile.

### Known
- **A Windows checkout that already has the toolkit's archive needs `nmake` in
  `third_party/matoya` to take this**: the demo's CMake keeps an archive it finds.

### Open
- **The Arc presenting to another GPU's monitor still grows**: 127 MB in five minutes by handle, a
  thread-safe device with a view per draw and a single-threaded one with its view kept alike, in
  jumps of about 27 MB with 0.6 to 0.8 KB a draw between them, and by planes too; its processor
  time flat. About 0.3 KB of that is the second device's clear alone, which a decoder may not
  share. Whether it levels off is not known.

### Not run
- Against an established host: the pictures here are a second device's clears, the arrangement of
  2026-10-27, whose figures this reproduces.

## 2026-11-04 - The host's own display lists 30 Hz

### Changed
- **Every monitor of the display driver lists twelve common sizes at 30, 60, 120, 144 and 165
  Hz** ([11 §1.5](11-drivers.md)), where it listed thirteen at 60, 120, 144 and 240: a stream asked
  for 30 a second plugged the host's own display again for the rate, and windows moved onto it.
  1680x1050 and 240 Hz are no longer listed; a mode not listed is still a replug of that monitor
  alone.
- **The limit on a monitor's list, measured**: the system takes a monitor listing a hundred modes
  and refuses one listing a hundred and one, on Windows 10. The driver keeps to ninety.

## 2026-11-04 - A change of frame rate moves the running encoder

### Changed
- **A change of `fps` that moves the pace is asked of the running encoder**, as a quality is
  ([05 §4.3](05-host.md), [06 §3](06-api.md)), where it rebuilt the stream: NVIDIA's moves as it
  runs, in a call of under a tenth of a millisecond with no keyframe, and AMD's at a keyframe the
  runtime makes itself. The rebuild took the capture down with the encoder -- about a tenth of a
  second without pictures at every change -- and stays for the encoders that cannot move:
  Intel's, whose runtime refuses the buffer the move needs, and VA-API and Vulkan Video.
- `lowlat-encode`: `Encoder::set_fps`, answering what the move cost as `set_quality` does; a
  backend not shown to move answers that it must be rebuilt.

## 2026-11-03 - A frame rate that moves the pace rebuilds the encoder

### Fixed
- **A stream asked for a lower frame rate than it was built at smeared in motion**
  ([06 §3](06-api.md) `fps`): a change of rate moved the pacing alone, and the encoder went on
  sharing the rate out per picture at the rate it was built at, so 30 asked of a stream built at
  120 spent a quarter of the rate on each picture. Found at the desk at 60 and 30 on a 120 Hz
  panel. A change that moves the pace now rebuilds the stream around it, for one coded refresh,
  every guest keeping its seat; one that leaves the pace where it was moves nothing, and one asked
  while the stream is being built is taken before its first picture.
- **A change of bitrate, from the tray or a guest's message, no longer pins the frame rate** to
  the pace read back: the display's own rate, once chosen, stays chosen.

### Changed
- **The host's own display follows the frame rate only while it is the display streamed**
  ([06 §3](06-api.md) `virtual_hz`). With a change of rate rebuilding, each one put it at a new
  mode while another output was streamed -- plugged again for a refresh it did not list, which
  moved windows onto it -- and stalled the stream being watched for 400 to 760 ms against 115
  for the rebuild alone. Found at the desk the same day.

## 2026-11-03 - A frame rate changed while streaming is settled as a build settles it

### Fixed
- **A frame rate of zero asked of a running stream -- the display's own -- paced it at one
  picture a second** ([06 §3](06-api.md) `fps`), and a rate past the display's refresh was not
  bounded: a change made while the host streamed was taken as it came, where only a build
  settled it against the display. Found at the desk choosing the display's own rate from the
  tray on a 120 Hz panel: the guest's count of pictures rose by two every two seconds until
  another rate was chosen. A change is now settled against the refresh the last build settled
  at, and reads back as the pace it settled into; the host's own display, which follows the
  rate through a rebuild, was never affected.
- **A tray's quality or congestion level no longer pins the frame rate** to the pace it read
  back: it starts from the rate asked, so the display's own rate, once chosen, stays chosen.

## 2026-11-03 - The tray sets the frame rate, the quality and the congestion level

### Added
- **Three submenus in the tray, on both platforms** ([07 §5.1](07-platforms.md)): the
  frame-rate ceiling (the display's own rate, or 30 to 240, those past the captured display's
  refresh greyed and none where the display follows the ceiling), the quality (lowest latency,
  balanced, highest) and the congestion level (aggressive, sensitive, relaxed), each marking the
  setting in force. A change reaches the running stream as a guest's does and is recorded as the
  desk's; one made with nobody connected is kept for the next stream.
- **30 Mbps among the tray's rates.**

### Changed
- **The tray's status line is the state and how many guests are seated** -- "Streaming to 1
  guest" -- in its tooltip, its menu and its notices; the display, the size, the rates and the
  codec it carried before are each the marked entry of a submenu, or on the guest's own screen.

## 2026-11-03 - W2.9: the tray and the clipboard on Windows

### Added
- **The Windows host's own icon in the notification area**
  ([impl-plan-windows.md](impl-plan-windows.md) W2.9, [07 §10](07-platforms.md)): what the host
  is doing, a kick for each guest and the rate's ceiling, and a notice at the desk as a guest
  arrives and leaves. A thread of the host with a window on the session's desktop, no program of
  its own; a click is acted on by the loop that owns the guests and recorded as the desk's. The
  icon is the system's own display icon, added again whenever it is gone -- any program in the
  session can delete it -- and taken away as the host ends.
- **Copied text both ways on Windows**, behind `guest_clipboard` as on Linux
  ([07 §5.1](07-platforms.md)): a guest's text put on the desktop's clipboard with its bytes, so
  it outlives the host, and the desktop's text sent to the guests that may have it, read on a
  thread of its own, no more often than every 50 ms, and **not at all until a connected guest may
  have it**. The host's own write is not read back.
- **A copy its program marked for clipboard monitors to skip reaches an owner and no other
  guest**, whatever the setting: a password manager's copy stays on the machine, or with the
  machine's owner.

### Changed
- The tray's menu, its description of the room and the desk's two actions are one for both
  platforms; Linux's tray is unchanged.

## 2026-11-03 - W2.9 planned: the tray and the clipboard on Windows

### Decided
- **The Windows host does what Linux's session side does, itself**
  ([impl-plan-windows.md](impl-plan-windows.md) W2.9): an icon in the notification area with the
  room's status, a kick for each guest and the rate's ceiling; a notice at the desk as a guest
  arrives and leaves; copied text in both directions behind `guest_clipboard`. Two threads of the
  host, each with a window on the session's desktop: no program of its own, no channel and no
  helper. A probe comes first.
- **The notice is the notification area's own**, a balloon on the host's icon, put up by the host
  as the system account; whether the system shows and titles one from that account is the probe's
  first question.
- **A session's end is told through the tray's window**: the host shutting down at a shutdown, the
  host system changing at a logoff, wherever the system tells that window; a case it does not stays
  the known gap, measured.
- **Who may act through the icon is the console's desktop**: the person at it and a guest whose
  input reaches it; no other session, and no program in the session below the host's integrity.
  The Linux tray's deferred authorisation does not carry over.
- **Copied text is read only while a connected guest may have it**, and what a program marks for
  clipboard monitors to skip reaches an owner alone.

### Probed
- **A window of the system account takes the shell's messages and the application's own with no
  exception**, from any program in the session: one can open the host's menu, never choose from
  it -- a command or a key to the menu is refused. **Any program can delete the icon**, so it is
  added again whenever an update of it fails. Only the taskbar's broadcast needs its exception.
- **A clipboard read waits as long as another program takes to render what it announced**, with no
  limit of the system's own: fifteen seconds for one that hung fifteen. The read has a thread of
  its own.
- A killed host's icon stays until the pointer passes over it, as any program's does; the notice
  from the system account is shown and recorded as the same program's run by the user.

## 2026-11-02 - A still picture refined until it settles

### Changed
- **A picture that stops changing is refined until the encoder has nothing left to spend on
  it**, rather than for a fixed fifteen pictures: until every picture of the last 200 ms coded
  small (under a quarter of a picture's share of the rate), counted once the change itself is
  paid for, and for three seconds at most. On a cut path a changed page codes at
  the quantiser's ceiling and the encoder repays it before it refines, so the fixed count left
  text soft: on 1080p text at 2 Mbit/s it stopped at 22 dB, where refining until it settles
  reaches 41 dB in 2.6 s (45 dB in 1.4 s at 4 Mbit/s, 50 in a second at 8). The frame rate is
  not what to lower on such a path: at the same rate a scroll is no sharper at 30 or 20 a second,
  a still page refines no sooner, and each picture takes two to four times as long on the wire.
  The stream's periodic report counts the pictures sent to refine.

## 2026-11-01 - The congestion level, live, minor 37

### Changed
- **The congestion level moves while a host runs** ([06 §3](06-api.md)): it is
  `lowlat_host_video_config.cg_level`, in the word after the quality, set with the rest of the
  video configuration and read back with it. A move reaches every guest from the next pass -- the
  thresholds its session counts by and the ratio its controller judges by -- with nothing rebuilt
  and no keyframe, and a guest seated after it runs at it from the start. The configuration's own
  `cg_level` is `reserved3`.

## 2026-11-01 - The congestion level in each guest, the rate across a rebuild

### Fixed
- **The congestion level reaches each guest's session** ([06 §3](06-api.md),
  [01 §10](01-protocol.md)): the session counted its stale fragments at the default's thresholds
  whatever level was set, so a level moved only the controller's ratio. *Relaxed* now tolerates
  its own delay, and level 0 is stale by construction, as both documents say.
- **A rebuild is made at the rate and the floor a running stream was moved to**
  ([06 §3](06-api.md)): a stream rebuilt for another output, a guest's codec or a display's mode
  ran at the ones the host started with until the next change, while the configuration read
  back the live ones.
- **A guest's controller opens at the floor in its own unit**: it opened about five percent above
  it until its first climb.

## 2026-11-01 - The quality, live, minor 37

### Changed
- **The quality moves while a host runs** ([06 §3](06-api.md)): it is
  `lowlat_host_video_config.quality`, set with the rest of the video configuration and read back
  with it. A move is asked of the encoder only when it differs from the one it runs at, and costs
  what the encoder makes it cost ([05 §4.1](05-host.md)): nothing on NVIDIA's encoder and on
  Intel's H.264, one keyframe on AMD's and on Intel's H.265 in or out of the highest setting, a
  rebuild on VA-API and Vulkan Video. The configuration's own `quality` is `reserved2`.
- **NVIDIA's encoder codes one reference at every setting**, in both codecs, which keeps its
  parameter sets the same at all three.
### Fixed
- **The effort each setting asks for is stated the right way round** ([06 §quality](06-api.md),
  [05 §4.1](05-host.md)): the tables had the fastest and the most thorough swapped.

## 2026-10-31 - The header's enumerations, minor 36

### Changed
- **Every family of values in the header is an enumeration** ([06 §11](06-api.md)): thirteen
  runs of defines are enumerations with the values they had. The decoder's state and the pad
  buttons take their families' prefixes, `LOWLAT_DECODER_STATE_*` and `LOWLAT_PAD_BUTTON_*`.
- **What the library writes is typed by its enumeration** ([06 §1](06-api.md)): in C++, where
  `LOWLAT_ENUM_BASE` declares each one's 32-bit width, a field reads into its enumeration with
  no cast and holds any value a newer library writes; in C it is the platform's enumeration,
  four bytes as the integer was. Five enumerations name the zero a status reports before a
  build. No byte moves.
- **`lowlat_host_config_default` is `lowlat_host_default_config`, which fills the caller's
  structure** ([06 §3](06-api.md)) and returns a status, refusing one shorter than the
  configuration: by value, a newer library wrote its whole structure into a return slot a caller
  built against an older header had sized. The new name makes such a caller fail to load rather
  than call the new signature the old way.
### Fixed
- **No call makes a reference of the caller's structure.** The release read a whole frame
  where a caller built against an older header passes a shorter one, and three calls that fill
  a structure claimed a valid value in every field before writing one.
- **The header's generation keeps every feature guard**: a guard closed with a comment inside a
  feature's block had left the next feature guard read as already open, and dropped it. The
  generator's form for a width put such guards there before it was rewritten; no header
  published had one.
### Decided
- **One `typedef enum` for both languages** ([06 §1](06-api.md)), its width under
  `LOWLAT_ENUM_BASE`, which is `: uint32_t` in C++ and empty in C. The generator's own form
  splits the name between the languages and tests the C standard's version, which MSVC leaves
  undefined in its default C mode, so the header test rewrites it.

## 2026-10-31 - W4.3: a withdrawn pad permission, and Guide

### Fixed
- **A withdrawn pad permission lets go of every pad** ([05 §7.2](05-host.md)): a sixteen-button
  pad is centred and a pad sent as its reports unplugged. Both had kept their last state until the
  guest left, the guest's own unplug refused for want of the permission; an unplug needs none now.
### Changed
- **Guide is the owner's alone** ([05 §7.2](05-host.md)): for a guest that does not own the host
  a press of Guide is dropped and a whole state is taken without it, on Windows also from a pad
  played on the bus from its reports. The header says what `owner` decides.
### Decided
- **A release taps no lock** ([05 §7](05-host.md)): a guest leaving, losing the keyboard or losing
  focus leaves the host's locks as they are.
- **Pen and touch stay deferred on the host** ([05 §7](05-host.md)), as on the client.

## 2026-10-31 - M1: the macOS client's gate

### Fixed
- **Caps Lock from a Mac toggles a host once a press** ([10 §8](10-client.md)): the demo sends each
  change the window reports as a tap, the release 100 ms behind the press. A host that toggles on
  a press alone had toggled once every two.
### Measured
- The gate against an established host across the Internet and this project's host: every layout
  each sent, in both kinds, the decode 1.7 to 2.8 ms at the median, 21 to 23 percent of a core by
  handle and 28 to 36 by planes; the keyboard, the mouse in both modes, a DualSense by USB and by
  Bluetooth, sound and the microphone; the software pair refused by default and decoding both
  codecs where allowed.
- Game Mode forced on reaches a client with no bundle: a Bluetooth DualSense reported 125 times a
  second against 65; the decode did not move measurably ([07 §13](07-platforms.md)).
- Beside the established Mac client on the same host: the processor alike and less memory; with
  both on vsync this client a frame later on screen, with its vsync off sooner than the other's
  on. Its present still takes about 14 ms with vsync off, inside the toolkit's Metal present: open.

## 2026-10-31 - M1.5: the client's macOS zip

### Added
- **The client's macOS zip** ([06 §3b](06-api.md)): the client half as one static library holding
  arm64 and x86_64, with the header, from the build workflow and the script it runs
  (`scripts/package-client-macos.sh`), every check read from the copies it zips; no shared
  library in it and nothing signed. A second job links the zip's library natively on Intel and on
  the oldest system a runner offers.
### Fixed
- **Every macOS build is for macOS 11** ([07 §13](07-platforms.md)): the C and assembly the crates
  compile took the SDK's own version, 26.4, so an application linking the static library for 11
  was warned of each such member. The workspace's cargo configuration names the floor.
### Changed
- **The ABI gate's static test links three ways on macOS**, for macOS 11 with the linker's
  warnings as errors: as C, and with thin link-time optimisation and dead-stripping as C and as
  C++, the C++ program throwing exceptions of its own on either side of the contained panic.
- **A C++ application's log callback lets no exception out** ([06 §9](06-api.md)).
### Measured
- An application's link-time optimisation, thin or full, in C or C++, links the static library as
  it is on both architectures; dead-stripping takes the test program from 2.0 to 0.82 MB. A
  bitcode library for optimisation across the languages is refused by Xcode's linker, whose LLVM
  is older than the compiler's.
- The zip's library linked and ran natively on Intel (macOS 15.7.9) and on macOS 14.8.9.
- From the development Mac through a public relay service to a host across the Internet: over UDP
  for five minutes the round trip 110 ms against 28 direct and at most 0.01 percent lost in any 30
  seconds; over TCP 113 ms and at most 0.55 percent, the service's stream stalls as from Windows;
  over UDP under the translation layer nothing lost.

## 2026-10-30 - M1.4: the desk on macOS

### Fixed
- **The host's cursor on macOS** (the demo's toolkit): drawn at its pixels on the screen's, where
  a 2x display showed it at twice its size with the click off by as much, and kept over the
  window, where the system's own arrow had come back on almost any move.
- **A key let go while Command is held comes up**: the system's dispatch drops that release,
  and the toolkit's event loop hands it to the window ([10 §8](10-client.md)).
- **A wireless DualSense's lights follow the host** ([10 §8](10-client.md)): once connected the
  pad takes no light write until a report of its own resets its lights, so the library hands
  the application that reset once a connection, and the host's earlier light write behind it.
### Changed
- **The demo sends Command as the GUI key on macOS**, as an established Mac client does, and
  Caps Lock as the window reports it, one message a change: the press and release the plan had
  made of it tapped a host that follows the mask twice.
- **The demo's line counts the keys the host was last told are down**, a number, never which.
### Measured
- The decode's speed follows the process's load: 1440p paced at 16 ms, 4.0 to 4.8 ms for H.264
  and 6.2 to 7.4 at 4:4:4 ten-bit, 1.9 to 2.0 and 2.4 beside a busy thread; nothing a client can
  set moves it ([10 §5.3](10-client.md)).
- Thread classes: every thread starts at the default; a short periodic burst runs on the
  efficiency cores at any class. App Nap takes a hidden client without sound and the session's
  figures do not change; no class raised, no activity held ([07 §13](07-platforms.md)).
- Sound plays under the translation layer through SDL.

## 2026-10-30 - M1.3: the handle on macOS

### Added
- **A picture by handle on macOS is its IOSurface** ([06 §3b](06-api.md), minor 35):
  `LOWLAT_HANDLE_IOSURFACE` and `lowlat_frame.surface`, each plane imported by its index, the
  allocation the surface's identifier, the kind followed per picture with no keyframe.
- **The demo draws handles through Metal**, and its line each second carries the kind on screen
  and the process's processor time.
### Changed
- **The toolkit's Metal renderer imports a surface's planes** once per allocation, keeping eight,
  bound for the draw alone.
- **The system's software decoder's pictures are copied** on macOS ([10 §4.3](10-client.md)), no
  longer lent: it writes into a buffer it has handed out while it is held, as CI's virtual Mac
  showed. Lent and exported pictures are the hardware's alone, and the table says `handle` only
  where the hardware decodes.
### Measured
- A plane imports in about 20 us; the planes kind's upload of a 1440p picture costs 0.75 to
  1.65 ms, 3.0 to 5.1 under the translation layer.
- Alternating the kinds every 30 seconds at 1080p: 25 percent of a core by handle against 35 by
  planes, 31 against 39 under the translation layer, and a picture on screen 2.6 to 7 ms sooner
  at the median; the decode 0.2 to 1.4 ms slower by handle.
### Corrected after CI
- **The decoder table's tests judge each probe by itself.** On CI's x86_64 macOS runner, under
  the translation layer, a probe made seconds after another found no session the hardware
  decodes where the first had found one, while the other tests' hardware sessions were failing
  their first pictures, and the table's test had compared the two. It now reads the table's
  handle against the same probe's words, and the handle test judges each choice by its own
  outcome; each failed when broken.

## 2026-10-30 - M1.2: the system's decoder and the demo on macOS

### Added
- **The client half on macOS** ([06 §3b](06-api.md), minor 34): `liblowlat.dylib`, named
  `@rpath/liblowlat.dylib` so an application finds it through its own run path, and
  `liblowlat.a`; no host is built or declared there.
- **VideoToolbox** ([10 §5.3](10-client.md)): H.264 and HEVC, ten-bit and full chroma where the
  system decodes them, through the hardware, and the system's software decoder where the
  hardware refuses; its frameworks opened by path at run time; pictures in the library's
  reader's order, handed out where the decoder wrote them.
- **Full chroma in two planes**, `LOWLAT_FORMAT_NV24` and `LOWLAT_FORMAT_P410`, and the layouts
  named by an enumeration, `lowlat_format`, with the values they had.
- **The codec library's pair on macOS**, found in the package managers' directories by full path.
- **The demo on macOS**, through Metal, for either architecture; the SDL script builds one static
  library holding both.
### Changed
- **A first picture the hardware refuses goes to the software decoder** on macOS
  ([10 §5.3](10-client.md)), as a session the hardware cannot make does at the probe; the status
  is logged. Met on a virtual Mac running x86_64 under the translation layer.
- **Each plane of a picture carries its own pitch** in the frame queue ([10 §4.3](10-client.md)).
- **The toolkit's upload takes each plane's own address and row length**, so the demo draws a
  picture's planes as the library hands them out on every platform.
### Measured
- Every reference clip bit for bit through the hardware on both architectures; the system's
  software decoder gets the multi-slice H.264 clip wrong and is the only one that decodes MBAFF.
- A process's first decoding session costs 50 to 78 ms and a new one about 4; the frameworks are
  found in 21 ms on arm64 and 119 under the translation layer.
- Five-minute sessions on the development Mac: every layout from this project's host at 54 to 60
  pictures a second, the decode 1.9 to 2.2 ms at the median and 32 to 38 percent of a core; an
  established host's H.264 and HEVC at 20 percent; the x86_64 demo under the translation layer
  at 37.

## 2026-10-29 - M1.1: the network shell on macOS

### Changed
- **The IO shell runs on macOS** ([02 §5, §6](02-io-shell.md)): the wait is a kernel queue
  carrying the socket, the wake as a user event beside an armed flag, and the pass's deadline as
  a critical timer in the same call; the receive is the system's batched call, found by name,
  with each datagram's arrival address, and a datagram a call where the call is not found.
- **Every v4 send carries its own mark and source** as control messages, since the dual-stack
  socket refuses the v4-level options; don't-fragment and the hop limit go through the v6
  options, which cover v4 sends; an IPv4 socket holds a port while the dual-stack one binds it.
- **One send a datagram on macOS**: the batch starts with offload off there, so nothing is
  refused or logged.
- **The relay's stream opens in the relay's own family**, so it can be marked, and raises no
  broken-pipe signal.
- **The port mapper runs on macOS**: the gateway is the routing table's answer for a destination
  beyond the network, the machine's identifier the system's own, and its connection raises no
  broken-pipe signal.
### Measured
- A queued burst of 2550 x 1200 B drains in 3.1 ms at the median through the batched receive and
  4.1 a datagram a call; a wake reaches the parked loop in 19 us; a 5 ms deadline lands 50 us
  late, where the queue's own timeout lands 600 to 1300 us late.
- The batched send measured no cheaper per datagram than a send each: 4.2 us either way, 7
  percent less at 64 a call.
- Bursts sent over the LAN lost nothing at the Mac's socket in either receive; datagrams were lost
  on the way, in both alike.
- With the Mac saturating its own wireless upload, an EF-marked round trip took 10.2 ms at the
  median and 18.4 at the 99th percentile against 13.8 and 24.7 unmarked; the network service type
  on top measured no better and is not set.
- The workspace's tests pass on arm64 and on x86_64 under the translation layer, 853 each, and
  on Linux and Windows as before; each new check failed when broken.
### Corrected after CI
- **The soak's tests take turns.** The churn counts the process's threads and descriptors, and
  the soak's other tests ran beside it: CI's x86_64 macOS runner counted 8 threads before the
  churn and 6 after, the two that left being another test's loops, so a leak test failed on
  threads that had gone. Reproduced on the development Mac with a longer churn, every time; with
  the tests taking turns, none in sixteen runs, and Linux and Windows as before.
- **The port mapper's tests wait for the status they assert.** The fake gateway's table holds a
  mapping before the mapper has read the gateway's answer and stated it, so a read the moment the
  table holds it can see none: CI's Windows runner read port 0 for a mapped range. With the
  status delayed 150 ms, the three tests that read it so fail as they stood and pass as fixed.

## 2026-10-29 - M0.4: macOS in CI and in the licence gate; M0 closed

### Changed
- **CI lints and tests macOS on every commit** ([08](08-testing.md)), in the Windows form, arm64
  and x86_64 each on a runner of its own, the second under the system's translation layer.
- **The licence and advisory gate checks both Apple targets.** No crate enters the graph for
  macOS alone, so it finds what it found before.
- The core's own cipher keeps its software path on arm64 (the maintainer's decision): the
  processor's instructions would shorten the simulator's longest test from 581 s to 442 s, and
  live sessions seal with the vetted library, which uses them already.

### Measured
- M0's gate: the whole workspace builds, lints and passes its tests on both Mac architectures --
  748 each -- and on Linux and Windows as before.

## 2026-10-29 - M0.3: the whole workspace builds for macOS

### Changed
- **The client and the library build empty on macOS for now** ([impl-plan-macos.md](impl-plan-macos.md)):
  the client stands on the network shell's platform module, which macOS gets next, so the seam
  and the library's client half come with it, as on Windows before its client phase. The
  step's plan had the library's client half here; corrected at the build.
- **The host's crates build empty on macOS**, and the service says no host runs on the
  platform and exits ([00 D14](00-overview.md)). The client's tests take the host's crates only
  where they build.

### Measured
- The whole workspace builds and lints for arm64 and for x86_64, and its tests pass on both --
  748 each, under the translation layer for the second -- and on Linux and Windows as before.
- The simulator's longest test takes 581 s on arm64 and 607 under the translation layer, against
  186 on Windows: the core's own cipher, which the simulator seals with, runs in software on
  arm64 unless the build asks for the processor's instructions.

## 2026-10-29 - M0.2: the decoders and the sound crate build for macOS

### Changed
- **The GPU vendors' runtimes and their bindings stay on Linux and Windows**
  ([impl-plan-macos.md](impl-plan-macos.md)): NVIDIA's compute and decode runtimes, the
  encoder's generated headers, and the decoder built on them. The packed full-chroma layouts,
  which only those platforms' decoders hand back, go with them.
- **The sound crate's capture is the host's**, and stays on the platforms a host runs on; its
  codec builds everywhere.
- The decoder crate's tests take the host's encoder and capture crates only where a host runs.

### Measured
- The three crates build, lint and pass their tests on arm64 and on x86_64 under the
  translation layer, in the form Windows checks them in; nothing on Linux or Windows behaves
  differently.

## 2026-10-29 - M0.1: the shared primitives on macOS

### Changed
- **The precise sleep is a kernel-queue timer marked critical on macOS** ([02 §2](02-io-shell.md)),
  armed once, where macOS lacks the absolute sleep Linux uses; the spin margin stays 100 us.
- **The address wait uses the system's own primitive on macOS** ([02 §3](02-io-shell.md)): the
  public pair where the system has it, the private one below, each found by name at run time;
  the portable table is left to systems with neither.
- **The loader refuses a bare name on macOS** ([07 §13](07-platforms.md)); a caller names the
  file it means.

### Measured
- Every ordinary timed wait on macOS runs late by an eighth to a quarter of its length -- a
  sleep, an absolute one, a kernel queue's timeout, at any thread priority or task role: 2 ms
  landed 260 to 510 us late. A critical timer landed 30 us late at the median and 60 at the 95th
  percentile; ten precise 5 ms sleeps land within 200 us at the median, and the coalesced sleep
  put in their place landed 1.16 ms late.
- A wake reached a waiter parked in the kernel in 17 us at the median through the public pair,
  the private one and the portable table alike.
- A library planted in the working directory opened by its bare name in an ordinary process.
- The common tests pass on arm64 and on x86_64 under the translation layer, and on Linux and
  Windows as before; each new check failed when broken.

### Corrected after CI
- **The precise sleep's test reads the timer it arms, not the clock.** CI's x86_64 macOS runner
  preempted half of ten precise sleeps, 0.3 to 1.8 ms late, and the median failed; and a
  coalesced sleep lands on time whenever something else wakes the processor -- a quarter of
  twenty on arm64, more than half under the translation layer, measured on the development Mac
  with the critical timer taken out -- so no landing time tells the two apart on every machine.
  The test now checks the change the sleep arms: one shot, in nanoseconds, marked critical. The
  landings are a measurement run by hand on an idle Mac: twenty 5 ms sleeps within 7 us on both
  architectures.

## 2026-10-29 - M planned: the macOS client

### Decided
- macOS gets the client half alone, never a host, on arm64 and x86_64 from macOS 11, shipped
  as one universal library, signed ad hoc ([impl-plan-macos.md](impl-plan-macos.md),
  [00 D14](00-overview.md) amended, [07 §13](07-platforms.md)).
- The platform seams first (M0), moving code and adding no behaviour, as W0 did; then the client
  (M1): the IO shell, VideoToolbox and the demo, the handle, the desk, packaging.
- The address wait is the system's public one where it exists and a private one below it, and
  the receive the system's batched one, each found at run time with a fallback
  ([02 §3, §6](02-io-shell.md)). The socket's v4 options are refused on a dual-stack socket
  there, so the mark and the source go per datagram, don't-fragment through the v6 option, and an
  IPv4 socket holds a port while the dual-stack one binds it ([02 §5](02-io-shell.md)).
- VideoToolbox first, then the machine's own LGPL pair, found in the package managers' library
  directories ([10 §5.3](10-client.md)); a picture of the handle kind is one IOSurface, imported
  by plane ([10 §4.3](10-client.md), [06 §3b](06-api.md)).
- The system's interfaces are generated bindings in the driver crate, and the demo keeps its
  toolkit, patched for the handle kind and two keyboard faults.

## 2026-10-28 - The session's writes to the service carry the deadline; the demo's toolkit rebuilt on change

### Fixed
- **A helper's or a tray's writes to the service wait at most the channel's deadline**, and a
  frame not taken ends the connection, which its read loop then makes again. Before, they
  waited for as long as the service did not read, and a failed one left the connection in use,
  part of a frame behind it ([07 §5.1](07-platforms.md), rule 3). This closes the deadline
  entry's Known item.
- **The demo's makefile builds the toolkit again when anything it is built from has changed**,
  not only when its archive is missing: a kept archive linked a toolkit layout the demo's
  sources no longer agreed with, and neither the compiler nor the linker said so. This closes
  W1's Linux gate entry's second Known item.

### Checked
- A test holding one end of a socket pair as the session's and never reading the other: the
  write fails in about 0.2 s and the connection is shut, its own end reading as ended at once.
  With the deadline raised to 3 s the test fails on its 1 s bound, having waited 6.2 s: a frame
  cut short waits once for the part written and once more for the write that fails, so a frame
  takes up to twice the deadline (the previous entry corrected to say so).
- The demo's makefile: up to date, no toolkit run; a toolkit source or one of its `deps`
  headers touched, one run and the archive rebuilt; after it, none.
- fmt, clippy, the daemon's tests.

### Known
- **The Windows demo build still keeps its toolkit**: its CMake defines the toolkit's build
  only when the library is missing at configure time. Not changed here, where it cannot be
  built.

## 2026-10-28 - Three small fixes: the demo's repeated pad states, a GPU test, the login script

### Fixed
- **The demo sends a pad's state only when it changed.** A worn stick's jitter inside the
  deadzone marked the pad changed and the same state went again -- 17,075 of a DualSense's
  18,049 states in ten minutes at W1's Linux gate. Each pad keeps the state it last sent and
  skips an equal one, and forgets it when a session starts, so a new host gets each pad's next
  state. This closes that gate entry's first Known item.
- **The capture's exported-layout test runs on a display device.** It exported from a
  conversion-only device, which carries no external-memory interface, and on every real GPU the
  call aborted the whole test binary, the tests after it with it; ignored by default, it had not
  been run since. It passes on the NVIDIA, AMD and Intel drivers.
- **The login script parses without a warning on Python 3.13**: its docstring names a Windows
  path, whose backslashes read as escapes.

### Checked
- The exported-layout test on all three Vulkan drivers, and the capture crate's GPU tests run
  whole on NVIDIA (11, none aborted); the demo built and its websocket check passed; fmt,
  clippy.

### Not run
- The demo's change against a live pad: the pads had been unplugged by then.

## 2026-10-28 - The local channel's writes carry a deadline

### Fixed
- **A session-side program that stops reading no longer stops the service.** The service wrote
  to its helpers and trays with no deadline while holding a lock its own loop needs, so one
  that stopped reading -- hung, or stopped -- would in time stall signaling for every guest. A
  write now waits at most 100 ms for room (a frame cut short at most twice that, as the next
  entry measured), and a program that has not taken one is dropped, its connection shut, which
  also ends the thread reading from it ([07 §5.1](07-platforms.md), rule 3).

### Checked
- A test holding one end of a socket pair as a tray and never reading it: the frames fill the
  buffer and the peer is dropped in about 0.2 s. With the deadline raised to 3 s the test fails
  on its 1 s bound.
- fmt, clippy and the daemon's tests.

### Known
- **The other direction has none yet**: a helper's or a tray's own writes to the service still
  wait for as long as the service does not read, and a failed one leaves the connection in
  use.

## 2026-10-28 - lowlatd holds an offer that needs approval, then declines it

### Fixed
- **An offer that is neither the owner's nor marked to skip approval is no longer admitted.**
  `lowlatd` admitted every relayed offer within its capacity, so an account the host was
  shared with got in without the approval signaling asked for. Such an offer is now held
  unanswered for 35 s and then declined ([04 §3](04-signaling.md)); every offer's log line
  names both flags.
- **`--approve-shared` admits them instead**, each with the permissions signaling relayed; off
  by default, since it opens the host to every account it is shared with.

### Checked
- **Live, an established client on an account the host was shared with, not pre-approved**:
  the offer arrived with both flags clear and was held; the client gave up by itself after
  30 s, reporting that the host had not approved in time, and the decline followed 5 s later.
  Declined after 15 s instead, the client reported a decline at once. Nothing reached the host
  when the client gave up.
- **The owner's offer**, this project's client on the host's own account, arrived with both
  flags set and was admitted and streamed as before.
- **`--approve-shared`, live**: the same shared account's offer, both flags clear, was admitted
  at once with the permissions signaling relayed (keyboard, pointer and pad) and streamed HEVC
  at 120 pictures a second for 20 s with its input, no resend asked.
- fmt, clippy and the daemon's tests.

### Known
- **Nobody can approve one guest at a time yet**: `lowlatd` has no prompt, so an account the
  host was shared with is admitted only when signaling marks it pre-approved, or by
  `--approve-shared`, which admits every one. An approval from the tray is the local channel's
  question ([07 §5.1](07-platforms.md)).

## 2026-10-28 - Four contributions: GNOME's scanout and HDMI name, the conversion beside a game, Intel's HEVC

### Fixed
- **GNOME's ten-bit scanout imports.** It scans out `XRGB2101010`, blue lowest, and only the
  red-lowest word was mapped, so the first capture failed at import and a guest was sent no
  picture ([07 §3](07-platforms.md)). A layout with no equivalent is now refused naming its
  format.
- **GNOME's HDMI output is found in the layout.** The session names the kernel's `HDMI-A-<n>`
  as `HDMI-<n>`, so absolute input spanned the picture alone and the pointer left an HDMI
  screen for the panel beside it; the name is read as the device's
  ([09](09-compatibility.md), other desktops).
- **HEVC streams from Intel's low-power encoder.** On the integrated parts it codes no
  predicted slices and says so through its prediction direction; handed one, it hung the video
  engine after the first picture. Where a device requires the second list, a predicted picture
  goes out as a low-delay bidirectional slice whose second list repeats the first
  ([05 §4](05-host.md)).
- **A game on an AMD GPU no longer holds the stream on its last picture.** With a raised
  priority granted, the conversion runs on a compute-only queue family at that priority;
  refused, the device is made as before and the refusal is said once ([05 §3](05-host.md)). The
  service's bounding set carries `CAP_SYS_NICE` for it ([07 §6.1](07-platforms.md)).

### Checked
- **On the development machine (Linux, KDE)**, the four together on this branch: the bar
  (1,433 tests); the conversion exact on NVIDIA's, the AMD open driver's and Intel's Vulkan
  drivers, each refusing the raised priority to an unprivileged process and falling back; the
  Vulkan encoder's stream the same byte for byte; the Arc A380's HEVC moved to low-delay B and
  decoding clean in software and on the Intel, AMD and NVIDIA decoders, the AMD encoder's
  stream unchanged byte for byte; KDE's output names as before. CI green on each merge.
- **The contributors' own runs**, GNOME Shell 50.1 on Ubuntu 26.04 with established clients: a
  Renoir APU under a game, 265 held pictures in about 80 s to none and the conversion 0.6 ms;
  an Alder Lake iGPU's HEVC from one picture and an engine hang to 591 pictures and none; the
  HDMI screen placed at its offset, the pointer staying on it.
- **The raised priority granted**, under the packaged service with its new bounding set: an
  established client at 2560x1440 from the RTX 5060, no refusal logged and the conversion 0.12
  to 0.15 ms at the median.

### Not run here
- A GNOME session; a game load.

## 2026-10-28 - W1's gate on Linux: both Sony pads through SDL's HID layer

### Checked
- **Ten minutes at the desk against an established host**, from a cold connect, on the
  development machine's Linux side: H.264 at 120 pictures a second, 8.1 ms from arrival to
  present (the median second; the worst second's p99 32 ms), decode 1.4 ms and read-back 1.4 ms
  by planes, the reader at most one picture behind, the process's memory flat after its first
  30 s. Keys, buttons, the wheel and pointer motion sent and none dropped, relative mode in and
  out three times, 25 pointer pictures with no miss; sound whenever the host played; 1,350
  resend requests answered, the recent loss at most a ten-thousandth.
- **Both Sony pads through SDL's HID layer**, a DualShock 4 and a DualSense, each opened by SDL's
  own driver for it: 18,237 states sent and none refused. The DualShock 4's two sticks, both
  triggers to their ends and its buttons; the DualSense's left stick, d-pad, shoulder and
  touchpad, and its right stick at full range through SDL's gamepad layer alone after the run.
  The host took both as the sixteen-button pad, which is what states are sent as.
- The Linux bar on this machine's toolchain (1.99.1): 1,430 tests and none failing, the two
  dual-stack tests among them; SDL 3.4.18 built from its release and the demo against it, the
  websocket reader's check passing.

### Known
- **The demo sends a pad's state again when nothing in it changed.** Stick jitter inside the
  demo's 2,000 deadzone marks the pad changed, and the state it sends is the one before: 17,075
  of the DualSense's 18,049 states repeated the last, against 6 of the DualShock 4's 195.
- **The demo's makefile builds the toolkit only when its archive is missing**, so a tree that
  already has one keeps it across a change to the toolkit's sources, headers included, with no
  build error. `make -C third_party/matoya clean` before building the demo after one.

### Not run
- The DualSense's triggers and face buttons: its sticks are faulty, a fault of that pad.
- A rumble from the host (it sent none), and the pads as their own reports
  (`LOWLAT_PAD_RAW`), which an established host reads only in a mode its owner sets.

W1's gate is passed in full.

## 2026-10-28 - The browser transport's record layer moved, and no advisory exception left

### Changed
- **The DTLS record layer is on 0.9, and the certificate's crates moved with it** (P-256 0.14,
  ECDSA 0.17, X.509 0.3, SHA-2 0.11): the elliptic-curve 0.14 line, where the fixed
  `crypto-bigint` is, so the last advisory exception is gone and `deny.toml` carries none. The
  certificate is made through a profile of its own -- subject as issuer, no extensions -- since
  the builder dropped its manual one; it comes out as before, a version 1 certificate with the
  same fields.
- **A server-role link runs its timers once when it is made.** The record layer draws the
  random its answer carries on that first run, and a first flight met before one now panics
  it. The host is always the DTLS client, so only the tests' guest side takes that role.
- **The first retransmission is jittered**, a second and a quarter either way, where it was a
  second flat; the test that reads it reads the window.
- **The fuzz crate's lockfile follows**, and takes the XML reader's fixed release with it,
  which the day's first pass left out there.

### Checked
- **The pipe's measured exemption holds, to the allocation**: over the benchmark's ten seconds,
  393,290 allocations on the host side and 343,886 on the guest's, as before the move; per
  datagram 12.4 to 12.5 us at p50 against 12.8 to 13.1 on the same machine the hour before, and
  16 to 24 us at p99 against 17 to 33.
- **What a browser sees of the host is unchanged**: its first flight offers the same version,
  suites, groups, signature algorithms and extensions, in the same order, and the certificate
  decodes to the same fields.
- Both platforms' bars (Windows 1,468 tests and none failing; Linux 1,428 with the two
  dual-stack tests that fail on every run there); the fuzz crate built, and the pipe's two
  targets a minute each from their corpora, clean.
- **Live, the service on this build**: a stock browser client on Chrome over the browser pipe --
  the handshake and the association up 0.4 s after the answer, through the usual INIT collision,
  then 54 s of H.264 with input and sound, no retransmission, round trip 3 to 11 ms, a clean
  leave -- and a native client after it, 44 s of HEVC, the same.

### Known
- **RustCrypto's two generations side by side**: the core and the simulator are still on the
  0.10 line, so a client-only build carries 8 duplicated crates where it carried 1, and a
  host-only build 19 where it carried 5. Moving the core is its own change, measured on the
  envelope.

## 2026-10-28 - Dependencies: a nested gateway answer, and the minimum toolchain at 1.95

### Fixed
- **A deeply nested gateway description or answer took the process down.** The XML reader
  recursed once per nested element, and on a thread with the default stack, as the port
  mapper's is, 2,581 levels overflowed it in a release build and 135 in a debug one -- inside
  the node bound and both body caps, and any device that answers a search on the link can
  serve one. Its 0.21.2 reads element content without recursing. Two tests parse the deepest
  nesting the node bounds allow on a default stack; with the earlier release they take the
  test process down.

### Changed
- **The compatible releases taken across the lockfile**, 36 crates, with `generic-array` held
  at 0.14.7: `crypto-common` 0.1.7 pins it, and a plain update downgrades `crypto-common` to
  take 0.14.9, whose deprecations fail the lints in the core.
- **The minimum toolchain is 1.95, from 1.85**, which the workspace no longer built on. The
  number is what the resolver acts on: it holds back any release that asks for a newer
  compiler, and held back `time`'s fix for its advisory -- taken now (0.3.55), its exception
  gone. A CI job checks the workspace on the toolchain the manifest names, read from the
  manifest.
- **Three rewrites the new minimum makes available are allowed, not taken**
  (`manual_is_multiple_of`, `chunks_exact_to_as_chunks`, `collapsible_if`): applied, they
  rewrote 38 files, data paths among them, for no change in behaviour. `collapsible_if` also
  covers a plain nested `if`, which goes unchecked with it.

### Known
- **The browser transport's `crypto-bigint` advisory keeps its exception.** The fixed release
  is on the elliptic-curve 0.14 line, which the DTLS layer reaches from its 0.9 alone: a change
  of its interface and of the certificate's crates beside it, left for a change of its own.

### Checked
- Both platforms' bars on each change: on Windows 1,468 tests and none failing, on a clean
  Linux clone 1,428 with the two dual-stack tests that fail on every run there. The workspace
  checks clean on 1.95.0 on both platforms. The CI job's step, run as written, passes, and
  fails with the manifest set back to 1.85.

## 2026-10-28 - W1 closed: the gate on the development machine

### Checked
- **Ten minutes on every decoder** against an established host that sends neither ten-bit nor
  full chroma, at 2560x1440, H.264 and HEVC each, by planes: D3D11 on the NVIDIA, Intel and AMD
  GPUs, NVIDIA's, Intel's and AMD's own decoders, the LGPL pair and the system's decoder. Sixteen
  runs from the build workflow's zip, each on the decoder asked for, one build each, the
  process's memory flat across the ten minutes. Arrival to present, H.264 / HEVC: NVIDIA's own
  2.9 / 3.2 ms, D3D11 on the NVIDIA 3.1 / 3.4, the pair 3.8 / 3.9, the system's 4.0 / 4.5, D3D11
  on the Intel card 5.0 / 4.5, Intel's own 5.1 / 4.5, AMD's own 7.2 / 9.5.
- **Ten-bit and full chroma, both kinds**, against a second established host that sends both, at
  1920x1080 and 120 pictures a second in the full range: ten-bit on all eight decoders, by planes
  and by handle on the six that hand out both; 4:4:4 at eight and at ten bits through D3D11 and
  the vendors' own decoders on the NVIDIA and the Intel card, by both kinds, and through the pair.
  Thirty-two runs, each on the decoder and kind asked for, 119 to 120 pictures a second.
- **Mid-session**: the decoder walked every twelve seconds through every decoder on all three
  GPUs, by handle and by planes, the declaration made again for each -- ten-bit 4:2:0 where full
  chroma is not taken; planes to handles and back every ten seconds, with no rebuild; and the AMD
  GPU's driver restarted under a session decoding on it by handle: the device lost, found again
  under a new identity 1.4 s later, the decoder built again at 1.7 s, the full rate back within
  three seconds.
- **Recorded**: the presentation by handle on the decoding GPU's own monitor and presented from
  another GPU's -- composed by the system in every case, 13.6 to 14.7 ms from the present to the
  screen at 120 a second, the render to present 0.24 ms on the display's own GPU, 2.7 ms from the
  Intel card and 1.0 ms from the AMD; every driver lets a shader read the decoder's output, on
  every committed clip, and the copy route decodes too; full chroma on the NVIDIA and the Intel
  card and refused by the AMD; the toolkit opens a picture's textures once per allocation (since
  W1.9). **How long a released slot stays unread**, measured once with a build that timed each
  slot from its release to the decoder's next take, not kept: by handle through D3D11 on the AMD
  GPU at 120 a second, as little as 0 to 3 us, its decoder near its limit; AMD's own decoder from
  12 us, the NVIDIA mostly from 4.4 ms (once 76 us). On the integrated GPU the renderer's wait
  before each acquire is the whole margin, as W1.4 expected.
- **The attended half** -- input, the cursor and relative mode by hand -- the maintainer's own
  run the day before.
- CI green on the pushed branch, every job, the Windows job decoding the clips through the pair
  and starting the demo.

### Known
- **D3D11 on the AMD GPU falls behind a demanding stream**: at 2560x1440 near 80 pictures a
  second it decoded in 12.7 to 13.5 ms, 63 to 65 ms from arrival to present with late fragments
  counted as loss, and at 1920x1080 ten-bit 120 a second by planes it kept 106 a second at 45 ms.
  The engine's low clock under one decode (W1.3); the automatic order takes AMD's own decoder
  there, which kept pace in every run.

### Not run
- The Gate C run on Linux, with both Sony pads through SDL's HID layer: left at the maintainer's
  word.

W1's gate is marked passed.

## 2026-10-27 - The GPU tests ask the caps for what a machine may lack

### Changed
- **AMD's encoder tests ask its caps for ten bits** -- the highest profile the engine codes --
  and skip their ten-bit HEVC legs where it has none: an older engine refuses the profile only
  once it is set, which failed three tests there. **The system decoder's allocation test skips
  HEVC** where the system has no decoder for it, as its clip test does.

### Checked
- On an older AMD laptop whose engine has no ten-bit HEVC and whose Windows has no HEVC
  extension, the four tests that failed there pass, each naming the leg it skipped; on the
  development machine every leg runs, ten-bit included, and passes.

## 2026-10-27 - W1.10: the client's Windows zip, and the software decoder in Windows CI

### Added
- **The client's Windows zip** ([impl-plan-windows.md](impl-plan-windows.md) W1.10,
  [06 §3b](06-api.md)): the build workflow's Windows job makes
  `lowlat-sdk-windows-x86_64-client-<commit>.zip` -- the client-only library as a DLL with its
  import library and as a static library, the header, the demo with that static library linked
  in, the three licences, the API and client documents, and `FEATURES` -- and its symbols as a
  second zip, through `scripts/package-client-windows.ps1`, which makes the same zip on a
  machine. Its checks read the zip's own copies: the DLL reports the client half and exports no
  host entry point, and the demo started with no peer names the library linked into it.
- **The software decoder in Windows CI**: an LGPL codec library built by vcpkg at the demo's
  baseline, its decoders alone, kept by vcpkg's binary cache; the clip tests that wait for a pair
  run on it, and the library's own tests with it named. The same vcpkg gives the toolkit's
  shader compiler, so CI builds the demo from a fresh checkout and starts it.

### Changed
- **The describe program runs on Windows too**, and fails an object that reports no host half
  but exports a host entry point.
- **The demo's release build writes its symbols**, its code still optimised whole.

### Checked
- Here: each check shown failing once; the clips through vcpkg's pair (9.0.2) and the whole
  Windows suite with it named; the toolkit built from a fresh checkout with its glslang; the
  unpacked zip linked from C against each library form; and the zip unpacked on a laptop with
  no build tools, its demo streaming from an established host on the laptop's own GPU and on the
  software decoder with an LGPL pair beside it.
- The build workflow's own zip, unpacked the same way on that laptop and on an older AMD one
  whose long-term-servicing Windows has no store: on each, the demo streamed from an established
  host on the laptop's GPU and on the software decoder, its window naming the decoder in use.
  Its demo and DLL import system libraries alone.

## 2026-10-27 - A client build leaves the browser transport out

### Changed
- **The browser transport is the IO shell crate's `web` feature**
  ([00, the crate map](00-overview.md#crate-map)): its record layer, the association over it and
  the certificate a session presents. The host's crate turns it on, as do the simulator and the
  fuzz targets that drive it. A client never speaks it, and a client-only build of the library
  resolved both state machines and 33 crates beneath them -- `chacha20poly1305`, `x25519-dalek`,
  `p384`, `hkdf` and a second `rand` among them -- for nothing: it now resolves 100 crates where
  it resolved 135. The transport's own tests ask for the feature, which a workspace build has
  through the host.

### Checked
- Both platforms' lints and tests as before, the transport's tests among them in a workspace
  build, the net crate linted alone without the feature, and a client-only build's graph naming
  neither state machine; both of the transport's fuzz targets build.

## 2026-10-27 - W1.9 closed: the demo decodes where it draws

### Decided
- **The demo offers no menu and reads no monitor** ([impl-plan-windows.md](impl-plan-windows.md)
  W1.9): it is a command-line tool driven by its knobs and chords, and offering a choice of GPU
  is an application's own interface's. W1's GPU menu, the check of which GPU drives the window's
  monitor and a placement rule taken from it are dropped; W1's decision and gate are amended.

### Changed
- **The demo creates its decoder on the GPU it draws on** ([10 §4.2](10-client.md)): on Windows
  it draws on the GPU the decoder is named on, else on the system's first adapter, which it now
  names to the toolkit itself, and with nothing named it creates the decoder there -- by handle
  always, by planes where a hardware decoder is listed there. Until now the library settled on
  its own first GPU and the renderer moved to whichever GPU the first picture of textures came
  from, so where the two orders differ -- a laptop whose panel is on its integrated GPU -- a
  session by handle took the renderer off the panel's GPU and presented across. Switching kinds
  now moves nothing. Pictures moved to another GPU by the decoder chord or a row picked there,
  or found again under a new identity after a device was lost, still bring the renderer after
  them.
- **A picture drawn again is not uploaded again.** When no new picture comes within its wait the
  demo draws the one on screen from the textures it is already in, and loads it all the same at
  least once a second, since the toolkit makes its renderer again, textures and all, whenever
  its device changes. By planes the RTX 5060's 3D engine went from 4.1 and 4.4 % of its time to
  2.0 % with about forty repeats a second, in one host's stream back to back, the new pictures'
  arrival to present unchanged at 2.8 ms.

### Fixed
- **Handles through Direct3D 12 or Vulkan on Windows**: such a session handed the renderer the
  textures' handles as if they were rows of planes. It is refused at start now, as on Linux, and
  the kind chord refuses handles where the renderer draws planes alone, on both platforms.

### Checked
- On the development machine against an established host: with nothing named, the decoder and
  the renderer on the system's first adapter by either kind, the kind chord switching both ways
  with no keyframe and no remake; each of the three GPUs named, both kinds, drawn on it; the
  decoder chord by handle walking every row, the renderer following each move to another GPU;
  the AMD GPU's driver restarted under handles, the device found again under a new identity half
  a second later and the stream drawn at full rate again two seconds after the restart; the
  kind chord under Direct3D 12 refused; a repeated picture captured from the screen whole. The
  demo builds at `/W4 /WX` with all four presets and on Linux from a clean clone.
- **Ten minutes flat** by planes and by handle on the GPU that drives the window's monitor:
  private bytes, handles and processor time level throughout, the host at 120 pictures a second.

### Measured
- A per-user GPU preference set to power saving reorders every adapter query the process makes,
  the high-performance one included, so under it the library's first GPU and the system's first
  adapter agree and the two builds place alike.

### Open
- **By handle on one GPU presenting to another's monitor the processor time climbs**: the AMD GPU
  drawing to the RTX 5060's monitor at 120 draws a second grew 58 KB a second, the 0.5 KB a draw
  left on 2026-10-27, and the demo's processor time rose from 29 % of a core at two and a half
  minutes to 101 % at ten. It is reached only when the GPU named for the decoder drives none of
  the window's monitors; below the toolkit, not pursued here.

### Not run
- Wireless Sony pads on Windows and the Linux pads through SDL, left to W1's gate; the pads'
  smoke, no pad being on the machine and no pad code touched.

## 2026-10-27 - The demo opens a picture's textures once

### Fixed
- **The demo grew by 14 KB a draw by handle, drawing on a GPU other than the display's**
  ([impl-plan-windows.md](impl-plan-windows.md) W1.9): the application toolkit opened every
  plane's shared handle again, with a new view, at every draw. It keeps up to eight imports
  now, found by the allocation the library names, as its GL renderer does, and the demo passes
  the allocation on Windows as it does elsewhere.

### Checked
- Without the library or a host -- the toolkit's renderer on the AMD GPU drawing textures that
  another device there writes, a picture every other draw, sixty draws a second, the window on
  the RTX's monitor -- the process grew 0.84 MB a second before, W1.6's figure, and 0.03 after;
  with the window's monitor on the AMD both stayed flat, and so did pictures uploaded by planes
  across the two GPUs. The demo builds on Windows and on Linux against the changed header.

### Open
- **0.5 KB a draw is left by handle across GPUs**, some 30 KB a second at sixty draws: drawing
  from textures another device shares while presenting to another GPU's monitor, below the
  toolkit, which opens and makes nothing per draw now; none by planes there, none on one GPU.
  W1.9's placement, planes drawn on the display's GPU when the decoding GPU drives no display,
  leaves that arrangement.

## 2026-10-27 - AMD's decoder refuses a stream larger than its engine decodes

### Fixed
- **A stream larger than AMD's engine decodes asked for a keyframe at every unit**
  ([10 §5.2](10-client.md)): the runtime initialises a decoder at any size, so H.264 wider than
  4096 -- a 5120-wide host's, say -- was taken and then failed at each unit, the host sending
  keyframes alone and the client showing nothing. The engine's limit is asked of the system's
  interface on the same device now, by a decoder built at the stream's coded size and dropped,
  and such a stream is refused at its first picture, as the system's interface refuses it.

### Checked
- A decoder for H.264 a macroblock wider than the engine decodes is refused before the runtime
  takes it, and a 1920x1080 one built, on the development machine's integrated Radeon (runtime
  1.4.37) and on a laptop's (1.4.31); the test fails with the question left out. Every clip
  still decodes bit for bit through AMD's decoder on both. The question costs 1.5 to 8 ms once
  per decoder built, nothing per picture.

## 2026-10-27 - AMD's encoder among the decoders' clips

### Added
- **Three clips from AMD's own encoder**, H.264, HEVC and HEVC Main 10 at 150x146. Its HEVC
  encoder pads the width to a multiple of 64 and the height to 16, so the picture the second
  codec's cropped clip codes at 152x152 it codes at 192x160 -- an AMD host's shape, 1366 columns
  coded at 1408. The clips had come from x264, x265 and NVIDIA's encoder alone.

### Checked
- On the development machine every decoder -- AMD's, the system's interface on three GPUs,
  NVIDIA's, Intel's and the system's own -- decodes the three bit for bit, as every clip before
  them. On the laptop with AMD's runtime 1.4.31, AMD's decoder, the system's interface and the
  system's own decode every 4:2:0 clip bit for bit, ten-bit HEVC and the three included.

## 2026-10-27 - W4 closed: the gate on the development machine

### Checked
- **The library's demo's pads**, a DualShock 4 and a DualSense on a laptop's USB, sent as their
  reports: each on the input driver as its product, delivering 2 and 9 ms after it was made; the
  controller libraries' HID layer named both, read the serial from the host's pairing report and
  the DualSense's firmware from its peer, the touchpad, both motion sensors and every button
  pressed; the lightbar, a rumble and the DualSense's trigger effects written back and felt on
  the real pads. Ten minutes, no fault. The game controller panel and the common game launcher
  named both by their products; a browser's HID chooser by the framework's string, and a
  browser's gamepad interface offered no vibration on the DualSense, as on the real one.
- **The setting**, through the application example's live switch: off, both pads the Xbox pad
  from their states; turned on mid-session, the pads plugged kept their family and the next
  plugged came as their products; turned off, they stayed until plugged again, then the Xbox pad.
- **The keyboard and the mouse**, the maintainer's run: every key class, typing on the lock
  screen and into an elevation prompt, the chord's keys raising nothing and the attention chord
  the service's; relative aim, both wheels, a drag held across the client turning its pointer
  relative; raw input naming a device, no injected flag.
- **The switch moved both ways mid-session** with Shift and the left button held from the demo:
  the button released on the old path 200 ms after the switch, Shift pressed again on the new one
  by the client's repeat while still held, and nothing held once the guest let go.
- **The host killed and the driver removed mid-session**, Shift and the left button held from an
  established client: both released 200 ms after either, and none of the driver's devices left
  3 s after; killed, the service started its next host; removed, the host ran on, its pad on the
  bus from its reports at once and its keyboard and mouse on the batch input call at the next
  input. Installed again by its script, the running host took the driver up at the next session.
- **The record**, a mouse motion through the host's own path to its arrival in raw input, the
  batch input call against the input driver's mouse, p50/p95/p99/max in microseconds:

  | | batch, 1 kHz | driver, 1 kHz | batch, 125 Hz | driver, 125 Hz |
  |---|---|---|---|---|
  | idle | 47/67/161/646 | 101/154/566/2074 | 57/103/431/979 | 114/180/419/908 |
  | one busy loop per logical processor | 43/73/312/916 | 78/117/282/1043 | 44/62/206/4567 | 81/111/220/10599 |

  One report of 4000 unmatched, idle at 1 kHz. From the switch to the mouse's first motion in raw
  input 13.5 to 18.7 ms on a slot used before; a device on a new node listed 6 to 15 ms after it
  is made (W4.0).
- **The package** installed again by its script with no prompt, test signing off. CI green on the
  pushed branch, the Windows job building the input driver; the Linux bar.

### Found at the gate and fixed
- With the library's demo on a laptop: AMD's decoder on a cropped stream and on ten-bit HEVC under
  an older runtime, and a ten-bit request without the second codec's bit -- the two entries below.

### Known and deferred
- **Two hosts signed in as one account on one machine take the same offers**: the first to
  connect serves the guest and the other's attempt fails. Seen with the application example
  beside the service.
- **The demo misses a pad plugged again within about two seconds**: it learns a raw pad is gone
  only from a failed read, so the host is told nothing.
- **The application example's signaling stopped once on a message that was not an object**, and
  connected again.
- **One pad report refused** as the pad moved to the bus at the driver's removal.
- **This host stays at the limited range** ([05 §3.1](05-host.md)), where an established host sends
  the full range a client asks for. Noted, not decided.

### Not run
- W4.2's pixel count at 125 percent and a machine with no mouse; a game on the pads' maker's own
  PC library.

W4's gate is marked passed.

## 2026-10-26 - Ten-bit HEVC on AMD's older runtime, and ten bits naming the second codec

### Fixed
- **Ten-bit HEVC ended the client on AMD's runtime 1.4.31** ([10 §5.2](10-client.md)): the
  HEVC decoder given a ten-bit stream corrupted the process's memory, whatever its low-latency
  mode; ten-bit HEVC is decoded by the runtime's ten-bit component now, which 1.4.37 takes too.
- **A ten-bit or full-chroma request without the second codec's bit got eight-bit H.264**
  ([05 §6.1](05-host.md), [01 §11.5](01-protocol.md)): an established client asks so when its
  ten-bit preference is on and its second-codec preference off, an established host answers on
  the second codec, and this host chose the codec from that bit alone. Either bit names the
  second codec now.

### Checked
- On the laptop with runtime 1.4.31, every clip AMD's decoder takes, the ten-bit ones
  included, bit for bit by planes and through the textures, where the process had ended at the
  first ten-bit clip; on the development machine's 1.4.37 the same. The library's demo there
  asking for ten-bit HEVC from this project's host: 1,700 pictures in 19 seconds, no fault,
  where it had ended within a second. Each new check broken once and seen to fail.
- Live, an established client on that laptop with its ten-bit preference on and its
  second-codec preference off: ten-bit HEVC from this project's host on two displays, the host
  moving from H.264 at each ask, where it had sent eight-bit H.264.
- Both bars: on Windows 1466 tests passed, none failed, the licences and advisories clean; on
  Linux 1426 passed, the licences and advisories clean, and the two dual-stack checks the
  virtual machine's network fails as before.

## 2026-10-26 - AMD's decoder at the size a stream shows

### Fixed
- **A cropped stream decoded nothing on an older AMD runtime** ([10 §5.2](10-client.md)): the
  decoder was initialised at the stream's coded size, and runtime 1.4.31 answered every unit
  of a 1920x1080 stream -- coded at 1088 -- that its size had changed. The client rebuilt, asked
  the host for a keyframe at every unit and showed nothing, the host sending keyframes alone at
  7 Mbit/s. It is initialised at the size the stream shows now; 1.4.37 took either.

### Checked
- A cropped clip of each codec committed beside the others, 136x120 coded at 144x128 and
  150x146 coded at 152x152: on the laptop with runtime 1.4.31 the H.264 one failed at its
  first unit before and both decode bit for bit after; on the development machine's AMD GPU
  both decode bit for bit, and through every other decoder there -- the system's interface on
  three GPUs, NVIDIA's, Intel's and the system's own -- every clip with them.
- Live, the library's demo on that laptop against this project's host: 1920x1080 H.264 decoded
  with no fault where it had decoded none, and 2560x1440, uncropped, as before.

### Open
- Ten-bit HEVC on runtime 1.4.31 ended the process mid-clip, once in the runtime and twice in
  an abort. (*Fixed the same day*, the entry above.)

## 2026-10-26 - W4.3 built: the report pads as their products on the host's own input driver

### Built
- **A DualShock 4 or a DualSense sent as its reports is that product on the driver** while the
  owner has `virtual_pads` on ([05 §7.2](05-host.md), [11 §2](11-drivers.md)): made at its first
  report in the first slot the driver gives its kind, its table filled from what the peer sent
  around a pairing the host makes up, its latest report held until the system lists it, and what
  a game writes to it handed back as an output report; a feature write answered on the host and
  sent nowhere. A pad whose device never comes, or goes, plays on as the Xbox pad from its
  reports, and a pad keeps its reports as the setting goes off. The answers a Linux pad gives are
  built where both platforms build them, Linux unchanged.
- **`virtual_pads` in minor 33** ([06 §3](06-api.md)), in a reserved byte of the input
  configuration: refused without the driver as `virtual_input` is, a set taking both or neither,
  and a start asking for it not refused for it; `lowlat_host_send_pad_report` refusing a feature
  write; `lowlatd --virtual-pads`; the application example's live switches.
- **The driver keeps 32 of a pad's output reports for the host**, the first dropped said, and
  gives the pads version 0x0100, as the real ones read on Windows.

### Fixed
- **A device taken as listed while raw input still listed the one before it** in its slot
  ([11 §2.4](11-drivers.md)), on the keyboard and the mouse since W4.1: where a slot was used
  again soon raw input went on listing the device that had gone for up to a second, under the
  same name and container, and the next device's first reports -- held keys included -- went to
  a device the system was not reading. A device counts as listed now only with every collection
  under a raw input handle of its own; a mouse's absolute collection, listed a few milliseconds
  after its relative one, is waited for too.

### Corrected
- The review's wait before a device goes, the keyboard's alone: **every kind waits again**
  ([11 §2.2](11-drivers.md)). A mouse deleted at once held the keyboard's removal beside it for
  about five seconds.

### Checked
- Offline: the switch both ways and a set taking both or neither, a pad keeping its reports as
  the switch goes off, a pad whose device goes played as the Xbox pad from its reports, the table
  the Linux host's answers, a feature write kept on the host and refused from an application's
  own device; each check broken once and seen to fail. Both bars: on Windows 1464 tests passed,
  none failed, the licences and advisories clean; on Linux 1425 passed, the licences and
  advisories clean, and the two dual-stack checks the virtual machine's network fails as before.
- On the development machine, the driver admitting the process: W4.0's checks; a pad's feature
  write answered and its answer unchanged, nothing handed to the host; its output report back by
  the interrupt write, the framework refusing it as a set-report; a guest's DualSense through the
  host's own devices listed 12 ms after its first report, a game's output report back 4 ms after
  that, the pad gone 52 ms after its unplug; the keyboard's and the mouse's checks back to back,
  the second's devices made while raw input still listed the first's -- taken as listed at once
  before the fix, every run, and listed after 490 to 999 ms with it, the positions then on their
  pixels within 2 ms.
- Live, an established macOS client's DualSense on a cable against the service: every button,
  the touchpad, both motion sensors, the lightbar, the player lights and the microphone's light,
  the trigger effects and the rumble, through eleven unplugs of a failing cable; its DualShock 4
  the Xbox pad, as that client sends one.

### Not run
- At W4's gate: the library's demo's DualShock 4 and DualSense, the setting changed mid-session
  and off, a game on the pads' maker's own PC library.

## 2026-10-26 - W4.3 reviewed: feature writes stay on the host, the pads checked against their consumers

### Decided
- **What a program on the host writes to a pad's features stays on the host**, on Linux and
  Windows alike ([05 §7.2](05-host.md), [01 §11.2](01-protocol.md), [11 §2.3](11-drivers.md)): the
  device answers it and nothing of it travels, where it went back to the peer as opcode 33's
  feature kind. A pad's features carry its pairing, test commands and, on a DualSense, its
  firmware update -- none a game needs -- and the peer applying one would change the guest's own
  controller. Output reports travel back whole as before. **An application holding its own pad
  device gives back output reports alone** ([06 §3](06-api.md)): from W4.3's minor
  `lowlat_host_send_pad_report` refuses a feature write with `LOWLAT_ERR_INVALID_ARGUMENT`, so no
  host of this project puts that kind on the wire.
- **`virtual_pads` without the input driver is refused as `virtual_input` is**
  ([06 §3](06-api.md)), with the same statuses, where it was accepted and gave the Xbox pad; a
  start asking for it is not refused for it. A pad already presented as its product whose device
  never comes, or goes, plays on as the Xbox pad from its own reports.
- **W4.3's build takes the review's findings** ([impl-plan-windows.md](impl-plan-windows.md)
  W4.3): a pad presented as its product keeps its reports when the setting goes off, which decides
  a new pad's family alone; the version the real pads show on Windows; `lowlatd --virtual-pads`;
  32 of a pad's output reports kept for the host, since a DualSense's names by its flags the parts
  it changes and a dropped one can lose a lightbar for good; a pad's end off the guest's thread,
  and the 50 ms wait before a device goes the keyboard's alone (*corrected at the build*: every
  kind's).

### Checked
- **The pads against their consumers, on the installed driver, before the host's side is
  built**: the maintainer's DualShock 4 and DualSense on USB, each relayed for ten minutes into a
  pad of its product on the driver, 150,000 reports each and none refused. The controller
  libraries' HID layer named each as its product, with a serial from the host's pairing report,
  the firmware from its table, the touchpad and both motion sensors at 250 a second, and sent the
  lightbar, the player lights, a rumble and the DualSense's trigger effects back whole, felt on the
  real pad; the common game launcher listed both as their products, on USB; the system's game
  controller panel by the products' names; a browser's gamepad interface gave both the standard
  mapping and the DualShock 4's vibration, as for the real pads. The framework's string, "HID VHF
  Driver", showed only in a browser's HID chooser and in the text its gamepad interface names a
  pad by. The real pads' feature answers on Windows are byte for byte the ones the driver serves.
- **A second pad of a kind is a new device to the system at every connection**: two DualSenses at
  once, five times, left ten device nodes behind, the second ready in 12 to 47 ms; kept as it is.

### Not run
- A game on the pads' maker's own PC library, and a browser's rumble on the driver's DualShock 4.

## 2026-10-26 - W4.2 built: a guest's mouse on the host's own input driver

### Built
- **A guest's mouse on the driver beside its keyboard** ([05 §7](05-host.md),
  [11 §2](11-drivers.md)): under the same switch (`virtual_input`, [06 §3](06-api.md)), made as
  it goes on or as a guest is admitted under it, in the first slot the driver gives its kind; the
  pointer held until the system lists the mouse, and through the batch input call where that has
  not happened within five seconds, where the driver gives no mouse and after it refuses a
  report.
- **Every button, wheel and motion on its relative collection**, whichever of the expansion's
  two pointers it went to, the held buttons in every report, the wheels in the units the peer
  counted, a move past a report's range split with nothing lost.
- **A position on the primary display on its absolute collection**, at the pixel the batch
  input call would have named -- the position taken back to that pixel by the system's own layout
  -- and **a position on any other display through the batch input call**, the collection
  spanning the primary alone.
- **A switch either way releases the buttons as well as the keys** the old way holds.

### Checked
- Offline: a click after a position and under motion, and both wheels, on the relative
  collection; a long move split, nothing lost; every pixel of a primary across two layouts, one
  with the desktop's corner left of it, landing on itself, and the positions off it refused; the
  switch letting go of a key and a button; each check broken once and seen to fail. Both bars:
  on Windows 1454 tests passed, none failed, the licences and advisories clean; on Linux 1420
  passed, the licences and advisories clean, and the two dual-stack checks the virtual machine's
  network fails as before.
- On the development machine, the driver admitting the process: the guest's mouse listed 24 ms
  after it was made, three positions on the 2560x1440 primary each on its pixel within 2 ms of
  the write, a relative move moving the pointer, and the mouse gone 54 ms after the switch went
  off; W2.3's sweep through the guest's own devices with the switch on landing every position on
  its pixel on all three displays, the primary's through the mouse and the others' through the
  batch input call.
- Live, a macOS client against the service with the switch on: the pointer moving in a game
  whose anti-cheat refuses the batch input call's motion; a window dragged; a browser game holding
  the pointer, aimed by relative motion; both wheels and a trackpad's pinch to zoom; and clicks on
  a second display, the position there through the batch input call and the click through the
  mouse. The primary display at 125 percent, its positions still where they were asked: the
  layout read in physical pixels. A browser's HID listing names both devices "HID VHF Driver",
  the framework's own name, which carries no product string of the device's
  ([11 §2.3](11-drivers.md)).

### Not run
- At W4's gate: the sweep's pixel count at 125 percent, relative motion in raw input naming a
  device, a machine with no mouse showing its pointer, a drag held across the client turning its
  pointer relative, and W4.1's checks, moved there.

## 2026-10-26 - W4.1's first sitting: the pointer placed as the desktop changes, no key held under Command

### Fixed
- **An absolute pointer fell short after the desktop changed around the captured output**
  ([05 §7](05-host.md)): the place was read only as a display opened, and a desktop that changes
  around an output whose own picture stays rebuilds nothing. Seen live: a game leaving exclusive
  fullscreen put every display back at its saved mode -- the host's own display from a guest's
  3420x2148 to 1920x1080 -- and a guest of the 2560x1440 primary, its desktop now 6400x1440 but
  still described as 7900x2148, reached only the top left of the screen, a reconnect keeping it.
  On Windows the stream reads the system's listing again once a second, the adapters left
  undescribed (0.17 against 1.44 ms a read), and takes a place whose rectangle the picture agrees
  with.
- **A key let go under Command stayed held from a macOS peer** ([05 §7](05-host.md)): its window
  never hears that release, and the HID keyboard's own repeat typed the key on until its next
  press -- Cmd+E, then `eeee`; on the batch input call the key stayed down unseen, and on Linux the
  display server repeated it. While a peer's mask holds Command, or Windows, or Super, no other
  key of it stays held: one down comes up as Command arrives, and one pressed under it goes down
  and up at once.

### Checked
- Offline: the place followed as the desktop shrinks around the output and as a neighbour moves
  past it; a rectangle of another size, a listing behind the picture and an output not listed
  not taken, and the listing taken once caught up; a key under Command a keystroke and its repeat
  another, its late release dropped, the right Command too, a key held as Command arrives let go
  first, the modifiers held; each check broken once and seen to fail. On the development
  machine: the cheaper listing the same as the full one, output for output, and an open
  display's place made stale read back once. Both bars: on Windows 1450 tests passed, none
  failed; on Linux 1420 passed, the licences and advisories clean, and the two dual-stack checks
  the virtual machine's network fails as before.
- Live, a macOS client against the service: after a game's exclusive fullscreen and back, the
  pointer reaching every corner of the picture; Cmd shortcuts typing once and leaving nothing
  held; Ctrl+Alt+Del asked for from the client leaving no key down.

### Not run
- The stream's read once a second has no offline check: no test drives the stream's loop on a
  real display, so the live run is its check.

## 2026-10-26 - W4.1 built: a guest's keyboard on the host's own input driver, and the switch

### Built
- **The guests' input has a live configuration of its own, on Windows alone** (minor 32,
  [06 §3](06-api.md)): `lowlat_host_input_config` with `virtual_input`, nested in the whole as
  `input` after the sound's, and `lowlat_host_set_input_config` and `_get_`. Switching it on asks
  the host's input driver first, and a driver that cannot be used is refused with a status of its
  own -- `LOWLAT_ERR_INPUT_DRIVER_ABSENT`, `_VERSION`, `_DENIED` or `_IO`, -700 to -703 -- changing
  nothing; a start asking for it is not refused for it, says why once and reads back off.
  `lowlatd --virtual-input` asks for it at start.
- **A guest's keyboard on the driver while it is on** ([05 §7](05-host.md),
  [11 §2](11-drivers.md)): made as the switch goes on or as a guest is admitted under it, in the
  first slot the driver gives; its keys held until the system lists it, which is when what is
  written to it starts arriving, and through the batch input call where that has not happened in
  five seconds, where the driver gives no keyboard and after it refuses a report. Each key goes
  out as the usage the system translates back to the key the batch input call would have typed;
  mute, volume and the media keys as consumer usages. **A switch either way first releases what
  the old way holds**; the keyboard switched off is let go of off the guest's thread, its end
  waiting while its neutral reports arrive.
- **The attention chord is never typed on it** ([05 §7.3](05-host.md)): a Delete going down
  while Ctrl and Alt are held -- on that keyboard or anywhere, as the system's key state says --
  goes through the batch input call, as it repeats and comes up; a Delete held on it when Ctrl
  and Alt come together over it is let go of there first, at once for its own Ctrl or Alt and at
  the next pass for another keyboard's, ahead of the keyboard's own repeat.
- **The host's handles follow the input driver away**: closed when the system asks for the
  driver's device back, or when its process ended, so an update or a removal waits on nothing of
  the host's.
- **The fields only Windows acts on are declared on Windows alone** (minor 32): `virtual_width`,
  `virtual_height`, `virtual_hz`, `virtual_fallback`, `wake_display` and `hold_memory_clock`. Off
  Windows the video configuration and the whole are sixteen bytes shorter, and a caller laid out
  as minors 27 to 31 is refused at the start by its size rather than read with its sound half
  sixteen bytes off; the C# example lays them out per platform as the header does.

### Fixed
- **A leaving guest's keys were never released on Windows** ([05 §7](05-host.md)): a key a guest
  held through the batch input call as its loop ended -- a dropped connection, a kick -- stayed down
  on the machine. A device's end releases what it held, which on Linux was the release; the batch
  input call has no device. The release now goes out as the guest's input does, whichever way its
  loop ends.

### Checked
- Offline: the chord's rule in both orders and under the system's Ctrl and Alt, the reports
  written only as they change, the consumer usage held newest, the hold's bound, every peer key's
  usage translating back to its key and the power keys to none, the refusals' statuses, the
  configuration's layout on each platform and the older layout refused off Windows, the leaving
  guest's release; each check broken once and seen to fail. The header generated with the
  Windows-only fields guarded whole, compiled alone as C and C++ and after the platform's own
  headers; the boundary harness setting and reading the input configuration on Windows. Both
  bars: on Windows 1446 tests passed, none failed; on Linux 1418 passed, the licences and
  advisories clean, and the two dual-stack checks the virtual machine's network fails as before.
- On the development machine, with the driver installed: a key typed as the switch went on held
  until the system listed the keyboard, 10 ms, then down on it; switched off with the key held,
  the key up at once and the keyboard gone 53 ms later; switched on again, the keyboard listed
  after half a second -- the wait a keyboard has when it comes back on a name just let go -- and a
  key down and up on it. The library's calls switched it as the driver allowed, and the driver's
  own checks passed again on the host's reworked side of its interface.

### Not run
- Live, with a guest: its keys arriving as a device's in raw input and with no injected flag in
  a low-level hook, every key class against a USB keyboard's, the lock screen and an elevation
  prompt, the chord's keys reaching applications and raising nothing, the switch moved
  mid-session with a key held; switched on with no driver installed; the driver's device
  restarted under the host's keyboard; and W4.0's driver taken up at the next switch-on.

## 2026-10-25 - W3.13 built and checked: the displays' GPU by its maker, or the power-saving one

### Changed
- **`gpu` takes `nvidia`, `amd`, `intel` and `igpu`** beside `auto` and an exact GPU's
  `VVVV:DDDD` ([11 §1.4](11-drivers.md), [impl-plan-windows.md](impl-plan-windows.md) W3.13). A
  maker is kept in the file as its number (`gpu 10de`) and taken as the first GPU of that maker in
  the system's high-performance order, at every start of the driver; `igpu` is the first GPU in
  the system's minimum-power order. A choice with nothing here falls back to the high-performance
  GPU with a warning; a driver from before reads either line as one it cannot read, and keeps
  that default.
- The library's settings are unchanged (the maintainer's decision): they say an exact GPU or
  none, and written back as read they keep whatever the file holds.

### Measured
- On the development machine the minimum-power order is the processor's Radeon, then the RTX,
  then the Arc; the high-performance order the RTX, the Arc, the Radeon. The system marks the
  Radeon the integrated GPU of a hybrid machine.

### Checked
- The driver installed on the development machine, a monitor held on it moved by each name:
  `nvidia` to the RTX, `intel` to the Arc, `amd` and `igpu` to the Radeon.

### Found
- **`auto` put the monitor on the Arc**, while every process of the signed-in user ranks the RTX
  first in the high-performance order. It gave the RTX until the RTX's driver was restarted
  earlier the same day; where the driver's answer comes from is not yet known. A maker's name now
  holds the RTX through such a restart.
- **The host's own display did not come back after the driver's update** while the host captured
  another output: plugged again only when it is the output asked for, and offered only while
  plugged, it could no longer be asked for until the host restarted.

## 2026-10-25 - The rate a stream runs at, logged; the collapse at 120 a second was the content

### Changed
- **Each guest's periodic report states the rate the encoder runs at**, beside the ceiling it
  already stated, and **every rate cut is logged** with the peak it was taken from, the
  throughput that peak follows -- resends included -- and the send window: the figures a
  congestion run has to read, where before the ceiling was the only rate said.

### Found
- **The collapse under a 7 Mbit/s bottleneck at 120 a second, at W2.8's gate, was the test
  content's.** The colour noise repaints every square every refresh: asked 1, 2 and 4 Mbit/s with
  no bottleneck, Intel's encoder sent about 9 at 120 a second, so nothing could fit it under 7.
  Under the bottleneck the congestion control had the encoder at its 1 Mbit/s floor within 2.5 s,
  at 60 and at 120 alike. With content whose bits follow the target -- fixed squares under a
  grain that moves every pixel -- the same bottleneck at 120 settled within a second: 42 cuts,
  none a keyframe, the pictures at 110 to 120 a second, the round trip 45 ms at the median
  ([impl-plan-windows.md](impl-plan-windows.md) W2.8, corrected).
- Open: a source that cannot fit the path is not shed to fit it. The resends take about half the
  link, the round trip reaches 1.6 s and the picture stalls for seconds at a time.

## 2026-10-25 - W2.8 built and checked: Intel's encoder on Windows

### Built
- **Intel's encoder on Windows** ([impl-plan-windows.md](impl-plan-windows.md) W2.8), on the
  D3D11 device of an output an Intel GPU renders where the GPU's driver names Intel's current
  runtime -- a monitor through desktop duplication, the host's own display read from its driver
  -- in H.264 and HEVC, ten-bit HEVC and full chroma at both depths, all from the host's
  conversion. One picture in the engine at a time, a second refused as the queue's back pressure;
  the rate as decided at the probe; the runtime's remote-gaming tuning in both codecs. The census
  asks the encoder itself, with nothing built.
- **The conversion drawn on Intel's GPUs** ([05 §3](05-host.md)): the same bytes as the compute
  pass, 2.8 to 5.6 times cheaper there.
- **The duplication's wait not entered while Intel's encoder holds a picture**
  ([05 §2](05-host.md)): with that wait back to back a picture took 11 ms from submit to
  collected against 3.8, and the loop ran at half the refresh.

### Checked
- On the development machine's Intel card (an Arc A380 beside the NVIDIA primary): ten minutes
  each of H.264 and HEVC from its monitor at 1920x1080 and 120 under moving content, and from the
  host's own display rendered there; ten-bit HEVC and full chroma at both depths, granted by the
  census.
- Mid-session: 5 % loss for 30 s covered by resends; a live raise past the build's rate, and
  H.264 back at it a second after a cut cleared; switches between the NVIDIA's monitors and the
  Intel's, the guest kept; full chroma granted at both depths; the lock screen, an elevation
  prompt and the secure attention sequence; the Intel's driver restarted twice, rebuilt on its new
  device in 1.3 to 1.7 s with the guest kept; the NVIDIA's driver restarted with the host's
  display on the Intel card, nothing rebuilt, the picture paused about 2 s.
- Established clients on macOS, Android and in a browser and the library's demo decoded both
  codecs: HEVC's bidirectional slices and H.264 under the remote-gaming tuning. The Linux bar.

### Measured
- The encode at the median at 1920x1080 and 120: H.264 2.9 ms and HEVC 2.3 from the monitor, 2.4
  and 2.0 from the host's own display; ten-bit HEVC 2.4, full chroma 3.3 at either depth.
- Against an established host on the same monitor -- the same client and content, one host at a
  time, the encode each reports -- at p50, p95 and p99: H.264 2.81, 2.92 and 2.94 ms at 10 Mbit/s
  against 5.05, 6.12 and 6.23 at its own 26.4. That host served no HEVC from the Intel's monitor,
  staying on the primary's.

### Decided
- **H.264 takes the runtime's remote-gaming tuning too** (the maintainer's decision, at the
  gate): without it the one-picture engine reached its limit at 120 a second, 6.5 ms at the
  median with a few pictures outlasting a refresh and the next refused; with it 2.9 ms, the rate
  at its 10 Mbit/s ceiling where it ran at 11.0 without, its picture sets sent once ahead of the
  first keyframe, and every client decoding it.

### Found
- **A bottleneck at 7 Mbit/s collapses the stream at 120 a second**, on Intel's encoder and
  NVIDIA's alike -- a few pictures a second at worst, loss to 41 %, the congestion control
  cutting twice a second -- where W2.7's AMD passed the same at 60: the shared congestion control
  at 120, a step of its own after W2.8. *Corrected the same day:* the test content's, not the
  congestion control's (the entry above).
- Once, after the Intel's driver restart, a duplication refused while it was made again left the
  guest's picture black for 90 s; not seen in a second restart.

### Fixed
- **An output asked for while the stream rebuilt for another reason was never noticed**: a
  joining guest asking for the host's own display just as its codec rebuilt the stream stayed for
  ten minutes on the output it asked to leave ([06](06-api.md) `output`). The loop held the
  requests against a count taken after the build, which already held that request while its name
  waited unread; the count is taken where the name is read now.

### Not run
- An integrated part of Intel's current runtime and the parts only the older runtime reaches,
  none at hand; an established client on Windows, none at the desk. Both CI jobs are green on the
  branch as pushed before the gate's fix, which passed the same checks on the development machine
  and in a Linux environment.

## 2026-10-25 - W3.13 planned: the virtual displays' GPU by its maker

### Decided
- **`gpu` takes a maker's name** -- `nvidia`, `amd`, `intel` -- kept as the maker's number and
  matched at each start to the first GPU of that maker in the system's high-performance order,
  and **`igpu`**, the first GPU in the system's minimum-power order; no `dgpu`, which `auto`
  already is ([impl-plan-windows.md](impl-plan-windows.md) W3.13, built after W2.8). On the
  development machine the minimum-power order's first GPU is the processor's Radeon, which the
  system marks integrated.

## 2026-10-25 - W2.8 probed: Intel's encoder, and a buffer its rate can come back through

### Decided
- **Intel's encoder takes the host's conversion**, as NVIDIA's does (the maintainer's decision;
  [impl-plan-windows.md](impl-plan-windows.md) W2.8): NV12, P010, AYUV or Y410 handed to the
  encoder as the conversion wrote them, each texture registered once and never copied, the colour
  description stated. The runtime's own conversion of the captured picture was measured and not
  taken: it adds 0.8 to 2.8 ms inside the encode, and it takes its matrix from the stated colour
  description the wrong way round -- BT.709 stated gives BT.601 levels -- so it lands on BT.709 only
  with no colour description in the stream.
- **The rate**: variable, the peak at the target, **the buffer made at six pictures of the session's
  ceiling**, and **each picture bounded at min(768 kbit, 3.1 pictures) by the encoder's own
  largest-picture limit**, moved with every live change. The encoder refuses to change its buffer
  live, and with a buffer under five pictures H.264's rate stays where a cut left it; a live change
  is made from the parameters the encoder was built with.
- **The wait**: the runtime's own wait for a picture, on the loop's thread; nothing on the device
  stands for it.
- HEVC's predicted pictures stay the runtime's low-delay bidirectional slices, and HEVC runs the
  runtime's remote-gaming tuning.

### Measured
- On the development machine's Intel card, one picture in flight, paced, at the median: H.264 2.8
  ms at 1920x1080 and 4.2 at 2560x1440; HEVC 2.7 and 3.9 (2.2 and 3.0 with the remote-gaming
  tuning, the same pictures). A minute of HEVC at 1080p and 60 a second, no picture over 10 ms past
  the encoder's first two, the 99th percentile 4.2 ms. Four in flight, HEVC: about 630, 415 and 200
  pictures a second at 1080p, 1440p and 4K.
- The host's conversion costs that card 0.9 ms at 1080p and 1.5 ms at 1440p, 0.7 and 1.2 with its
  clocks up.
- Bounded by the limit, the first keyframe took 54.4 KB where it took 94.5 KB unbounded, the encode
  unchanged. Plain predicted HEVC slices measured within 0.3 % of the bytes and 0.1 ms of the time
  of the bidirectional ones, at the same fidelity.
- Ten bits from P010 and full chroma from AYUV and Y410 decode as their source at the fidelity of
  eight-bit 4:2:0.

### Found
- H.264 on that card is no wider than 4096 and no faster than 165 pictures a second; HEVC reaches
  8K and 240.
- HEVC refuses a quantiser floor under 10 (22 at ten bits) and keeps its own.
- An encoder's first picture takes 5 to 12 ms in H.264 and 11 to 33 in HEVC.
- A live change made from the parameters the encoder reports back starts H.264 again with a
  keyframe; made from those it was built with, it does not.

## 2026-10-25 - W2.8 planned: Intel's encoder on Windows

### Decided
- **Intel's encoder joins NVIDIA's and AMD's on Windows** ([impl-plan-windows.md](impl-plan-windows.md)
  W2.8): Intel's own runtime, found and loaded as the client's decoder finds it, on the D3D11
  device of an output an Intel GPU renders, a monitor or the host's own display, in H.264 and HEVC
  and HEVC at ten bits and in full chroma where the part codes them; the encoder follows the
  captured output's GPU. A probe of the runtime comes before any of it is built.
- **The current runtime alone**: Tiger Lake's integrated graphics and every part after it, the
  discrete ones included. Broadwell to Ice Lake, which only the older runtime reaches, are a step
  of their own once such a part is at hand to check it; until then an output they render is
  refused, as before. No integrated part of the current runtime is at hand, so the development
  machine's discrete part stands for the runtime.
- **HEVC's predicted pictures as the runtime codes them by default**: bidirectional slices whose
  two lists name the one picture before, nothing reordered and no delay added, since some of
  Intel's integrated parts code no other kind.

## 2026-10-24 - A stream holds the GPU's memory clock

### Changed
- **A stream on an NVIDIA GPU holds the GPU's memory clock at a floor for as long as it runs**, on
  Windows ([05 §4.2](05-host.md)): the lowest clock the GPU lists at or above half its top, the top
  its ceiling. W3's gate had found the encoder's time following the memory clock, about 1 ms in
  the card's high state and 4 to 5 ms in its middle one; held alone, the memory clock took an
  offline encode at 1080p sixty a second from 5.1 to 5.9 ms at the median and 10 to 11 ms at the
  99th percentile to 2.11 and 2.16. The stream gives the clock back as it ends, and a host asked to
  hold gives back every NVIDIA GPU's as it starts, since a hold outlives the process that took it.
  `hold_memory_clock` in `lowlat_host_config` (minor 31, [06 §3](06-api.md)), off by default;
  `lowlatd` turns it on.
- A window moved round the displays, which brought the gate's encode back to 1 ms, was one burst
  of work among others: each lifts the card a state for seconds or minutes, and the state it falls
  back to is the driver's choice.

### Checked
- Two tests. The floor, the lowest clock at or above half the top, on the development machine's
  list and another generation's in any order: broken on purpose and seen to fail, the light-load
  405 MHz taken with the half dropped. And on the development machine, as the administrator, a hold
  under an encoder's load at 1080p sixty a second: held, the memory clock read 7001 MHz or more from
  the fifth second on, the driver sitting at the floor, an encode 2.05 ms at the median and 2.19 at
  the 99th percentile, at 18.3 W; given back, the clock fell to 405, the encode to 3.70 and 8.57, at
  15.5 W -- the second half the break showing the first is the hold's.
- The GPU found by the adapter's numbers on the development machine: one, listing memory clocks of
  14001, 13801, 7001, 810 and 405 MHz.
- Windows: format, lints and ASCII clean, tests 1429 passed, none failed, 154 ignored. Linux, on
  a clean clone with the change applied: ASCII and format clean, the supply-chain check, the three
  lint passes and the fuzz targets' check clean, tests 1414 passed and 88 ignored, the two that
  fail being the dual-stack resolution tests a machine without a second address family fails
  before the change as after it.
- Live, the service on the change, an established client at 1920x1080 sixty a second on the host's
  own display with a video playing on it: the memory clock at 7001 MHz throughout, an encode 1.74
  to 1.87 ms at the median and 2.5 to 3.0 at the 99th percentile, and 3.1 to 3.5 at the median at
  2560x1440 before the client asked for the smaller size. The hold taken off for two
  minutes mid-session: the card in its middle state within fifteen seconds, the encode 4.4 to 4.9
  and 8.3 to 9.8; put back, 1.74 to 1.79 and 2.1 to 2.3. About 2 W while held. Each rebuild, two
  size changes, gave the clock back and took it again within a third of a second.

## 2026-10-24 - W3 closed: the gate on the development machine

### Checked
- **The comparison, as the system account**: vblank to encoder input for the direct frame at or
  below the duplication at 60, 120 and 240 Hz within the spread between the run's own blocks,
  idle and under a load's GPU pass, the 240 leg with the host's display the primary; no picture
  of 12,000 converted again; the GPU scheduling mode recorded (off). **The blackout per source**:
  the duplication out for 0.4 to 49.8 ms at each switch to and from the secure desktop, the
  direct frame losing nothing.
- **Ten minutes each at 120 a second** from an established client on a remote Windows machine
  over the internet: the second codec 612 s at 120.0 a second, encode at a median 1.05 ms,
  composition to hand-over 0.24/0.59/0.80 ms at p50/p95/p99, a round trip of 9 to 11 ms; the
  first codec 649 s. Ten-bit, ten-bit with full chroma, and full chroma alone through the
  library's demo, each at 120 a second.
- **A size from a client's settings**: put and read again 0.43 s after the ask on the host's
  side; through the demo, with motion on the display, 0.54 to 0.57 s without pictures a size and
  0.26 to 0.29 s a turn.
- **With the host's display the only one**: the machine booted with no monitor, the default
  configuration plugging the host's display 1.15 s after the host started; the logon screen
  streamed, a sign-in through it, the desktop at the owner's size; the lock screen, the secure
  attention screen and an elevation prompt, pictures flowing through each with no rebuild.
- **Mid-session**: the host ended -- the service's next host 2.05 s later and the guest
  connecting again; the GPU's driver restarted -- 16.9 s without pictures, the first restart
  since a boot, the session kept; the display driver updated -- 0.33 s, the session kept; a
  logoff -- the session ended untold, the next session's host, the guest connecting again at
  the logon screen. No watchdog, no stop error, every display device in order.
- **Owners and others**: a size and a turn on a panel and on the host's display, turned back; a
  panel's size left when the last guest left; an owner joining on a panel leaving its size; a
  guest who is not an owner refused a size, a turn, a bitrate and a frame rate, each with its
  line, and its switch of output taken; an established client showing such a guest none of the
  three settings (the maintainer's observation).
- **A program in exclusive fullscreen** at its own size on the host's display: kept, the stream
  following it, the host's size back as it left. **A 320 pointer** drawn into the picture on the
  host's display and on a panel.
- **The controller**: an unelevated program's monitor plugged, put at a listed mode and one not
  listed, and unplugged; the host's refused it; the frame interface answering it and nothing
  taken; an owner refused a size and a turn on a monitor another program plugged; a kept monitor
  streamed from the driver, an unlisted size and a turn put on it, both back after a reboot.
- **Another vendor's virtual display**, an established host's own: captured through the
  duplication, its size left at a guest's arrival, a listed size from an owner's settings put and
  one it does not list refused.
- **The package**: installed fresh by its script, the script making the device, and as an
  update, each with no prompt and test signing off.
- CI green on the dependency fix that closed the gate (`ca9d0c4`): two advisories published
  during the gate had failed the supply-chain check, one fixed by a version, one with no fixed
  version reachable, ignored with its reason. The Linux bar on it, the supply-chain check
  included.

### Found at the gate and fixed
- A display gone past the wait for one taken for a refused configuration, and a refused mode of
  the host's display never asked again: the two entries below.

### Known and deferred
- **A guest's switch of output outlives the guest**: the next guest, an owner asking for nothing,
  arrives on the output the last one chose rather than the configured one. Noted, not judged.
- **The encoder's time follows the GPU's memory clock**: about 1 ms at the card's high memory
  state, 4 to 5 ms at its middle one, which a video playing on the host's display held it at.
  Measured, not acted on.

W3's gate is marked passed.

## 2026-10-24 - W3's gate: a refused mode of the host's display is asked again

### Fixed
- **A mode of the host's own display the system refused stayed refused for the whole stream**
  ([11 §1.5](11-drivers.md)). The host puts its display's mode as a stream is built and asked
  nothing more after; a new session's logon screen refused an owner's size for seconds after a
  logoff, and the owner signed in at the display's configured size, though the same mode was put
  at once from the signed-in desktop. A running stream now asks again every two seconds while a
  mode stands refused, one attempt each time, waiting no more than a tenth of a second; a mode
  that takes is a resize, which the stream follows as before.

### Checked
- A test of when a running stream asks again: at once when the hold was never asked, not inside
  two seconds of the last asking, at two seconds, and never with nothing refused. Broken on
  purpose twice and seen to fail: with no period, and with the refusal ignored.
- Live, the service on the change, headless: a logoff and an owner's client joining the new
  session's logon screen. The system refused the owner's size again as the stream was built, and
  the stream's next asking put it 0.4 s later -- two seconds after the first asking began; the
  owner signed in at its size.
- Windows: format, lints and ASCII clean, tests 1428 passed, none failed, 152 ignored. Linux, on
  a clean clone with the change applied: ASCII and format clean, the three lint passes and the
  fuzz targets' check clean, tests 1414 passed and 88 ignored, the two that fail being the
  dual-stack resolution tests a machine without a second address family fails before the change
  as after it.

## 2026-10-24 - W3's gate: a display gone past the wait costs no guest a preference

### Fixed
- **A display that did not come back within the wait for one took the guests' preferences off**
  ([05 §2](05-host.md)). The wait's deadline ended in the same failure as an encoder refusing a
  configuration, and that failure is answered by taking the highest preference off and
  remembering it: the guests were kept, though the line said they were ended, and every guest
  after them was held off the second codec, ten-bit colour and full chroma until a guest moved the
  capture or the host started again. Seen live with the host's display driver removed under a
  seated guest and installed again 21 s later. The deadline has an exit of its own now: nothing
  comes off; an output a guest asked for that never lit goes back to the one before it; otherwise
  every guest is ended with the capture's reason, as the deadline promised. On both platforms.

### Added
- **The demo asks a bitrate**: `LOWLAT_MODES` takes `<n>mbps` beside sizes and turns, each sent
  alone as a settings panel sends it ([examples/client/README.md](../examples/client/README.md)).
  W3's gate asks it as a guest who is not an owner.

### Checked
- Two tests: a display gone past the wait ends the seated guest with the capture's reason and
  leaves the codec, the depth, the chroma and the refusals as they were; an output that never lit
  goes back, ends nobody and clears the refusals. Each broken on purpose and seen to fail: with
  the old answer (a preference off and remembered, nobody ended), with a preference off while the
  guests are ended, and with the refusals carried back.
- Live, the service on the change: the display driver removed under a guest seated on the second
  codec and installed again 28 s later. 20.2 s into the wait the guest was ended with the
  capture's reason, its client saying the screen could not be captured; the stream stayed on the
  second codec; the host's display came back with the driver; the guest connecting again was
  given the second codec.
- Windows: format, lints and ASCII clean, tests 1427 passed, none failed, 152 ignored. Linux, on
  a clean clone with the change applied: ASCII and format clean, the three lint passes and the
  fuzz targets' check clean, tests 1414 passed and 88 ignored, the two that fail being the
  dual-stack resolution tests a machine without a second address family fails before the change
  as after it.

## 2026-10-23 - W4.0 on the machine: installed, checked and measured

### Changed
- **The input driver names no device's instance**; the virtual HID framework names each itself
  ([11 §2](11-drivers.md)). The name the driver gave reached the framework a character short, so
  two slots of one ten shared it, and two devices of one name stop the machine rather than being
  refused. A kind and slot is still one device at a time, in a container of its own.
- **A device goes 50 ms after its neutral reports**: the system's keyboard path dropped a release
  still on its way when the device was deleted, so raw input kept the key held.
- **The driver raises its own host process to the high class** as it loads: at the normal class,
  under load, a write waited 10 to 15 ms now and then and some mouse reports were lost.
- **An absolute position on an output other than the primary goes through the batch input call**
  (the maintainer's decision): the HID mouse's absolute range spans the primary display alone.

### Checked
- Installed, updated, removed and installed again by its script on this machine, no reboot; the
  six checks on the machine pass, a killed host's key included, its release now reaching raw
  input in 50 of 50 removals.
- W4.0's measurements: a device listed in raw input within 10 ms of its making and delivering
  within 5 ms of the listing; the absolute range and its pixel at 100 and 125 percent; the
  keyboard's forms and the consumer collection; the wheel's multiplier; a report's arrival in raw
  input against the batch input call, idle and under one busy loop per logical processor, at 125
  and 1000 a second; whole up to 2000 reports a second; a click on the relative collection
  landing where a move on the absolute one put the pointer, 300 of 300 idle and under load.
- The service's removal and install leave the input driver as they found it. A removal while a
  program holds a pad open goes through without blocking the host, but finishes at a reboot: the
  old driver host stays until then, and an install works at once meanwhile.
- The service's removal and install from the current source touch neither driver, the display's
  nor the input's, run from the staged folder on this machine.
- Owed: the driver found at the next switch-on, with the host's side; the pads' consumers at
  W4.3.

## 2026-10-22 - W4.0 built: the host's input driver and its package

### Added
- **The input driver** ([11 §2](11-drivers.md)): a user-mode filter above the system's virtual
  HID framework, `lowlat_hid.dll` from `lowlat-hid.inf` on `Root\lowlat-hid`, its declarations
  generated from the kit's and the SDK's headers by a script of its own. A handle makes one device
  of a kind it names -- a keyboard, a mouse, a DualShock 4, a DualSense -- through the device
  beneath opened by that handle; every write is checked against the kind before the system sees
  it; feature reads are answered from the device's table and what the system writes is completed
  at once and kept for the host's outstanding read; the handle's close submits the kind's neutral
  reports, then removes the device.
- **What the driver and the host share**, `lowlat-hid-proto`: the four kinds with their
  identities, descriptors, input reports, neutral reports and own answers, and the three
  requests; fuzzed on what the driver parses.
- **The host's side of it**: a device per handle, written whole, the system's writes polled from a
  read kept outstanding, and the checks on the machine.
- **Its package and install**: the packaging script, test-signed; an install script that makes
  the root device and installs, updates and removes the package with nefcon, an open-source device
  tool fetched pinned by its digest and shipped beside the script with its licence; CI builds the
  driver.

### Changed
- **The display driver's install script uses nefcon too**, and both staged folders carry it, its
  licence and each driver's package beside that driver's script, in place of the kit's device
  tool, which a published folder has no stated right to carry.

### Checked
- Each kind's descriptor read against the code that writes its reports and against its neutral
  report -- a pad's d-pad released, its sticks centred -- and every request read, written back
  and refused; each check broken once and caught. The setup information valid and the package
  signed. The Windows bar: fmt and clippy clean, tests 1425 passed, none failed; the Linux bar
  clean, tests 1412 passed but the two that need a `localhost` answering on both families.
- Owed: the install by its script on the machine, the checks there, and W4.0's measurements.

## 2026-10-22 - W4 reviewed: the mouse's buttons on one collection, a neutral report per kind

### Decided
- **Every button and wheel of the host's HID mouse rides its relative collection, and the
  absolute one carries positions alone** ([impl-plan-windows.md](impl-plan-windows.md) W4,
  [11 §2.3](11-drivers.md)). Each collection is a pointer of its own to the system, with its own
  buttons, so a release sent on the other would leave a button held, and a report of the absolute
  collection carries a position, so a button sent on it after relative motion moves the pointer
  back. As planned, buttons went with the pointer that moved last, which a client turning its
  pointer relative in the middle of a drag would have met with a button held or the pointer
  thrown back; with every button on one collection the drag goes on. Measured at W4.0 before the
  pointer is built: whether the system keeps a move on one collection before the click that
  follows on the other.
- **A neutral report per kind** ([11 §2.2](11-drivers.md)): a pad's d-pad is a hat whose released
  value lies outside its range, so a report of zeroes would hold it up and pull both sticks into a
  corner; the mouse's moves nothing.
- **The host lets the input driver go when the system asks for its device**, as the display's
  controller does, so an update or a removal waits on nothing of the host's; `lowlatd`'s flag with
  no driver says so once and keeps the batch input call.
- **W4.0 measures as well** how many reports the framework keeps for a device nothing reads yet and
  which it lets go when full, since a key's release must reach the system whoever keeps them; the
  mouse's two collections; and the driver's script installing, updating and removing it with no
  reboot.

## 2026-10-22 - A portable Windows host folder

### Added
- **A folder that runs the host with nothing installed but the display driver**
  (`scripts/stage-windows.ps1 -Portable`, `target/dist` by default): `start-host.ps1` logs in the
  first time and starts `lowlatd` as the system account in the console session, in a window of
  its own, the session and the log kept in the folder, the session's file readable by the system
  account and administrators alone; `install-driver.ps1` trusts the certificate the driver's
  package is signed with and installs the driver, and `-Remove` takes both back.
- **The login tool writes into a file it is named** (`--file PATH`), made when absent, restarting
  nothing; `--logout` with it revokes the session that file carries.
- **The service's folder carries the driver's install script too**, with the device tool and the
  package's certificate beside the package, since the service installs no driver.

### Checked
- Both folders staged from this build, each with the driver's package, its install script, the
  device tool and the certificate; the scripts parse. Earlier, on 2026-10-21: arguments passed
  through to the host, the signatures valid, nothing but the system's libraries loaded, the login's
  file written offline, and the system account's half run once from a copy -- the console session,
  the system account, and the host ending as not logged in.
- Owed: a login through the folder, and the driver installed by its script on another machine.

## 2026-10-22 - The service installs no driver: each has a script of its own

### Decided
- **The service installs no driver** ([impl-plan-windows.md](impl-plan-windows.md) W2's service
  decision amended, [07 §10](07-platforms.md)): `lowlatd install` and `uninstall` place and
  remove the programs alone. Each of the host's drivers -- the display's, and from W4 the input
  device's -- is installed, updated and removed by a script of its own, which the machine's
  administrator runs.
- **What needs a driver needs it installed** ([06 §3](06-api.md), [07 §10](07-platforms.md),
  [11](11-drivers.md)): the host's own display -- the output `virtual`, `virtual_fallback`,
  `virtual_width`, `virtual_height` and `virtual_hz`, the library's third half, `lowlatd display`
  and `lowlat-vdd` -- only where the display driver is installed, and `virtual_input` and
  `virtual_pads` only where the input driver is. Without the display driver nothing is plugged, the
  reason said once, and a stream asked for `virtual` waits as for a display that is not scanning
  out; a driver installed meanwhile is taken up with no restart.

### Removed
- **The display driver's install and removal from `lowlatd install` and `uninstall`**: the
  package is no longer copied beside the installed programs, the device no longer made or
  updated, and an uninstall no longer removes the device or the driver store's packages. A machine
  installed before keeps its driver until the driver's own script removes it.

### Found
- By the code, not run: the service's install never made the folder the display driver's
  settings live in, which only the driver's script makes, so on a machine whose driver came from
  the service's install alone every change of that file -- a monitor kept, the modes, the GPU --
  would have been refused for want of the folder. Closed by the script being the one install.

### Checked
- The Windows bar: fmt and clippy clean, tests 1401 passed, none failed; the Linux bar is
  unchanged by it, the install building for Windows alone. Looked for by name in each program, the
  device-installation calls the one before it imported are gone from the one built from it, and
  the service manager's calls are found in both.
- Owed: `lowlatd install` and `uninstall` on the machine leaving a driver's device and packages as
  they found them, and the display driver installed by its script on the gate's package leg.

## 2026-10-22 - W4 planned: the host's own input device

### Decided
- **A HID driver of the host's own on Windows** ([impl-plan-windows.md](impl-plan-windows.md) W4,
  [00 §D17](00-overview.md), [11 §2](11-drivers.md)): a user-mode filter above the system's
  virtual HID framework, written in Rust in this workspace, presenting a keyboard, a mouse, a
  DualShock 4 and a DualSense whose input the system takes as a device's -- no injected flag, a
  device named in raw input, the secure desktop reached with no thread attached. No Xbox pad: a
  HID pad never reaches the Xbox pad's interface, so the Xbox 360 pad stays on the ViGEm bus.
- **Input gets a live configuration of its own on Windows**, `lowlat_host_input_config`, set and
  read back through its own pair of calls as the sound's is ([06 §3](06-api.md)).
- **The keyboard and the mouse are the application's switch** there: `virtual_input`, off by
  default, the batch input call staying the default and the fallback; the devices exist only while
  it is on, and a switch either way first releases what the old path held.
- **A pad sent as its reports is presented as its product only where the owner sets
  `virtual_pads`** in the same configuration, off by default and live for the pads plugged after a
  change, since an established client's DualSense always sends its reports and a HID pad never
  reaches a game that reads only the Xbox pad's interface ([00 §D12](00-overview.md) amended for
  Windows; Linux unchanged).
- **The HID keyboard never types the attention chord**: a Delete under Ctrl and Alt goes through
  the batch input call, and the secure screen comes from the service's call alone
  ([05 §7.3](05-host.md)).
- **The driver's control interface admits the system account and administrators alone**, since
  its devices' input reaches the secure desktop and the console's session; it has no C interface.
  A device is bound to its handle, the driver submitting its neutral report at the handle's end,
  so a host that dies leaves nothing held.
- **The configuration fields only Windows acts on are declared on Windows alone** in the header
  from the switch's minor, the host's own display's included, so the configuration's layout
  differs by platform ([06 §11](06-api.md)).
- Built after W2's and W3's gates; W4.0 measures readiness, where the absolute pointer lands, the
  keyboard's forms, the wheel's multiplier and the latency against the batch input call before
  the devices are built on it.

## 2026-10-22 - A panel slower than the primary: its late pictures are the frame clock's

### Found
- **W2.7's late compositions at 60 were the host's frame clock, not the GPU**
  ([05 §2](05-host.md)). The RDNA 2 part's monitor at 1920x1080 and 60, beside the 120 Hz NVIDIA
  primary, runs at 59.885 Hz, and the duplication hands it 100 to 112 compositions a second, their
  timing moved by the beat of its refresh against the compositor's clock, every 4.4 s: on the
  clock for a while, then alternately up to 2 ms after it, then merged into one every 16.65 ms. The
  system hands each over within 0.15 ms at p99, measured taking every one as it lands. A copy of
  the stream's frame clock took up to 155 pictures in a row each a composition old -- 9.2 to 9.7 ms
  at p99, as at W2.7 -- and at the monitor's 120 it streams clean, 1.2 ms at p99.

### Decided
- Left as it is (the maintainer's decision, [impl-plan-windows.md](impl-plan-windows.md) W2's
  pacing decision): the host streams the primary display, its own display or a headless machine,
  each composed on the clock. The rules modelled for such a panel -- the frame clock's grid moved,
  or its deadline aimed at the refresh before, after a run of late pictures -- each fixed it, and
  each made some content near the stream's rate up to 8 ms later at the median.

## 2026-10-21 - W3.12 checked live

### Checked
- Live, the service on this build capturing the host's own display at 60 under the 120 Hz
  primary, the demo a guest of it as an owner, a program drawing 120 a second on the display
  twice for twenty seconds: composition to hand-over 0.19 ms at the median both times, p99 0.93
  and 1.02, where it had been 9.31 and 10.05 with the same program; pictures to the encoder 16.67
  ms apart, where they had been 16.94; none converted again.

## 2026-10-21 - W3.12 built: a display read from its driver paced on its own period

### Fixed
- **A display read from its driver could take every picture a composition late**
  ([05 §2](05-host.md)): at a mode below the compositor's clock -- the host's own display at 60
  under a 120 Hz primary, its default -- the driver is handed the first composition after each
  refresh of its own, and its refreshes and the compositor's drift past each other. The loop's
  deadlines sat on the compositor's clock, and once the two had drifted a composition apart every
  deadline landed just after a composition that carried no picture, the one before taken at
  every tick: 9.3 ms from the driver's acquire to the conversion at the median, live, with a
  program drawing 120 a second. The deadlines of a display read from its driver now sit on the
  slower of the clock and its mode; the duplication, which sees every composition, stays on the
  clock.

### Checked
- The period a test of its own, failing on the rule as it was. The frame clock fed a driver's
  pictures at four rates and five phases against a 120.001 Hz clock: on the driver's period no two
  pictures in a row taken past the margin, at most one in a hundred at all; on the clock's, 1,438
  in a row. Both bars: on Windows fmt and clippy clean, tests 1400 passed, the one failure the
  reclamation test's port taken by another program, passing alone and in the host crate's run
  again (205 passed); on Linux 1388 passed with the two that need a `localhost` answering on both
  families.
- Owed: live.

## 2026-10-21 - W3.11 checked live

### Checked
- Live, the service on this build capturing the host's own display and the demo a guest of it as
  an owner: its asked 2560x1440 put; a program taking the display fullscreen at 1280x720 for
  fifteen seconds left at it, the stream reading 1280x720 from the driver 0.25 s after the change
  and the guest receiving the program's sixty pictures a second; as the program left, the system
  put back the store's 1920x1080 and the host its 2560x1440, the stream there 0.5 s after. The
  program drew undisturbed, entering fullscreen once.

## 2026-10-21 - W3.11 built: a program's own mode on the host's display

### Changed
- **The host's own display is held against the system's restore alone**
  ([11 §1.5](11-drivers.md)): its mode is put as it is asked -- an owner's size, a refresh -- and
  afterwards only over the mode the system's store holds for it among the monitors connected,
  which is what another monitor's arrival and a program leaving exclusive fullscreen put back. Any
  other mode stands, and the stream follows it: a program in exclusive fullscreen at a size of its
  own keeps it. Before, the host put its mode back over any other. Measured on a monitor of the
  display driver held as the host holds its display, a program taking it fullscreen at 1280x720
  lost its size within a tenth of a second, and one that takes its size back flapped the display
  twice a second -- in the host, each a rebuild with a keyframe for the guests. A program asking
  for exactly the store's mode is still put over: nothing else tells it from a restore.

### Added
- **The controller reads the mode the system's store holds for a monitor**.

### Checked
- A program taking the held display fullscreen at 1280x720, and taking its size back whenever the
  display is not at it: the host's size put over it 18 times by the hold as it was, never with the
  rule, and put back over the system's restore once the program left. The rule a test of its own,
  each part broken once and caught; the hold's earlier hardware checks passing as they did. The
  Windows bar: fmt and clippy clean, tests 1399 passed, none failed; the Linux bar is unchanged by
  it, the controller and the host's own display building for Windows alone.
- Owed: the stream following a program's mode live, and the gate.

## 2026-10-20 - W3.10 checked live

### Fixed
- **A display named as the host lists it was refused**: the host lists an output as `DISPLAYn`
  and the system's interfaces take `\\.\DISPLAYn`, so `lowlatd` asked for every size and turn by a
  name no display had -- a size refused as one the display does not list, a turn as no display --
  and a kept monitor of the display driver named so would have been put as any display. The
  controller takes either form, and `lowlatd` compares names without the prefix.

### Added
- **The demo client asks for sizes and turns** (`LOWLAT_MODES`, `LOWLAT_MODE_EVERY`), in order
  once the session is up, as a settings panel sends each, and never before an output it named was
  asked for -- nor when the host does not list it.

### Checked
- Live, the service on this build and the demo a guest of it as an owner: the panel asked for and
  streamed; 1280x720, a quarter turn, upright and 1920x1080 each put on it 21 to 225 ms after the
  ask, the stream following each, and 3420x2148, which the panel does not list, refused with its
  reason. The name's checks each failing before the fix; the panel's hardware check passing again
  handed the bare name. The Windows bar: tests 1398 passed, none failed.

## 2026-10-20 - W3.10 built: a guest's mode on any display, put by lowlatd, an owner's alone

### Changed
- **A guest's size and turn reach any display on Windows** ([07 §5.1](07-platforms.md),
  [11 §1.5](11-drivers.md)): `lowlatd` puts an owner's request itself, the host running in the
  session -- on a panel or another vendor's virtual display through the system's display
  configuration, unsaved, a size the display does not list refused; on a monitor of the display
  driver that no program holds, through its controller; never on a monitor another program
  plugged. Before, every display but the host's own refused them.
- **Only an owner changes a display or the stream's rate** ([06 §13](06-api.md)): a guest's
  size, turn, bitrate, frame rate and permission to repeat a picture are refused with a line, on
  both platforms, whatever its client sent; which output is captured stays every guest's to pick,
  and the Linux tray counts as the desk.
- **The controller puts a size and a turn on any display by the system's name for it**.

### Removed
- **`lowlat_host_turn_own_display`**, added the same day and never published: the library turns no
  display, its own included, and `lowlatd` turns the host's display as the desk does. The minor is
  30 again ([06 §3, §11](06-api.md)).

### Checked
- An owner's size, turn and rate passed on whole and a guest's refused with nothing asked of any
  display; the road a panel, a kept monitor, another program's monitor and the host's own display
  each take; the refresh a size keeps; each broken once and caught. The header is the published
  minor 30's to the byte, and the ABI gates pass. The Windows bar: fmt and clippy clean, tests 1397
  passed, none failed; the Linux bar clean, tests 1387 passed with the two that need a `localhost`
  answering on both families.
- On the development machine, as a user, nothing saved: a panel at 1920x1080 and 120 put at
  1280x720 by its name, keeping its 120, then turned a quarter, a size it does not list refused,
  and the panel put back as it was; the host's own display turned a quarter by its name as
  `lowlatd` turns it, put at 2560x1440 while turned and still turned, then turned upright.
- Owed: an owner's request live.

## 2026-10-20 - The live video setter rebuilds only for what changed

### Fixed
- **Every live video set through the library rebuilt the stream** ([06 §3](06-api.md)):
  `lowlat_host_set_video_config` asked for its output and for the host's own display on every
  call, and either request is a rebuild, so changing only the bitrate cost a keyframe each time,
  where the table promises none. The stream now takes a configuration whole and asks only for
  what changed: an output named again, or named as it reads back -- the one being captured --
  and an unchanged request of the host's own display ask nothing, while another output or
  another request still rebuilds once, the last one winning over one still on its way. `lowlatd`
  sets each field on its own and never took this road.

### Checked
- A configuration set again with only its bitrate changed, with the captured output named, with
  another output and size, and changed back before the stream moved: failing on the old setter at
  the first, both requests asked again, and with each part of the rule undone at its own check.
  The Windows bar: fmt and clippy clean, tests 1394 passed, none failed; the Linux bar clean,
  tests 1387 passed with the two that need a `localhost` answering on both families.

## 2026-10-20 - W3.9 built and checked: the turn of the host's own display

### Changed
- **A guest's turn of the host's own display is put once** ([06 §3](06-api.md)): `lowlatd`
  relays the settings panel's, an application calls `lowlat_host_turn_own_display` (minor 31),
  and nothing holds it -- a turn made after, at the desk or asked again, stands. Before, it was
  refused.
- **The controller turns a monitor through the system's display configuration**, and puts a
  mode on a turned one at the desktop's sides, keeping its turn ([11 §1.5](11-drivers.md)).
- **A turned monitor stays on the duplication** ([05 §2](05-host.md)): its driver's picture
  checked the same as the duplication's, the pointer's shape the driver hands over turned for the
  panel.

### Fixed
- **A turned output looped through rebuilds when duplicated**: the duplication describes its
  mode at the desktop's sides and its picture at the panel's, and every open compared the two
  and asked for another -- a turned panel's since the duplication was built, and every turned
  monitor of the driver's since they were sent there.
- **A mode put on a turned monitor replugged it and lost the turn**: the desktop's own interface
  lists and takes a turned display's modes at swapped sides.
- **The direct frame's comparisons compared it with itself**: the latency A/B and the pointer
  test opened their duplication through the plain open, which since W3.8 reads any monitor of
  the driver from it as the system account; each now opens a real duplication and says so.

### Checked
- On the development machine, each check failing with its fix undone: a turned monitor opened
  with no rebuild asked and its quarter declared; the host's own display turned a quarter, put at
  2560x1440 while turned and still turned, turned upright again; the comparisons' duplication
  side a duplication. A turned monitor's driver picture against the duplication's: 0 of 2,073,600
  luma samples differing. The Windows bar: fmt and clippy clean, tests 1393 passed, none failed;
  the Linux bar clean, tests 1386 passed with the two that need a `localhost` answering on both
  families; the ABI gates at minor 31.
- **Live**, the service on this build capturing its own display: an established client's rotate
  turned it a quarter 53 ms after the ask, the stream rebuilt onto the duplication with the turn
  declared and held steady; turned back, upright 64 ms after the ask and read straight from its
  driver again. Sizes asked from the same client before it were put as before.

### Measured
- On a turned display the desktop's own interface lists every mode with its sides swapped,
  refuses a mode at the monitor's own sides and takes it at the desktop's with the turn kept; a
  turn through the system's configuration -- the path's rotation, the modes as they are -- is
  accepted both ways.

## 2026-10-20 - W3.8 built and checked: every monitor of the driver read straight from it

### Changed
- **Any monitor of the host's display driver is read straight from the driver**, not the
  host's own display alone: one plugged through `lowlatd display`, `lowlat-vdd` or another
  program's handle, its slot found in the driver's list by the output's name as the display
  opens ([05 §2](05-host.md), [11 §1.6](11-drivers.md)).
- **Only while the output stands upright.** The driver is told nothing of a turn, so a turned
  monitor is duplicated, its turn declared; a turn under a read from the driver is seen by the
  output's once-a-second look and rebuilt onto the duplication -- the host's own display's
  included.
- **The host's own display leaves the desk what nobody asked for** ([11 §1.5](11-drivers.md),
  [06 §3](06-api.md)): with no refresh asked -- neither `virtual_hz` nor a frame-rate ceiling --
  it is plugged for its size alone, the system restoring the refresh its display settings last
  saved, and a refresh set there after stands, the stream pacing from it; turned at the desk, it
  is left turned. Its size is still held, and a guest's turn still refused.
- The controller says whether a monitor is turned, its mode the monitor's own either way;
  `lowlat-vdd list` and `lowlatd display list` mark a turned monitor
  ([11 §1.5](11-drivers.md)).

### Fixed
- **A refresh set in the host's own display's settings was put back at once**: with no rate
  asked, 60 -- the change is itself a rebuild, which held the old one again.
- **A turn under a read from the driver went unseen**: the picture's size was checked, not the
  turn, and the declared turn stayed the one at open.

### Checked
- On the development machine, from the build and from one with each fix undone, every check
  failing on the latter: a monitor of the driver that is not the host's own, opened by its name,
  read straight from the driver as the system account and duplicated as a user; turned a quarter
  as the display settings turn one, duplicated with the turn declared, and turned under a read
  from the driver, rebuilt at the next look at the output; the host's own display, with no
  refresh asked, keeping 120 set at the desk and taking 60 when asked, left turned when turned at
  the desk, and plugged again at a refresh saved there. The name's match, the upright test and
  the refresh rule are tests of their own, each broken once.
- The Windows bar: fmt and clippy clean, tests 1391 passed, none failed; the Linux bar clean, tests
  1385 passed with the two that need a `localhost` answering on both families; the C header
  regenerated for `virtual_hz`'s words alone, and the ABI gate green on both.

### Measured
- **The system's configuration keeps a turned display's source at the monitor's own sides** and
  puts the turn on its path: 1920x1080 turned a quarter read back 1920x1080 with the turn on the
  path, and 1080x1920 as the desktop's pixels. So a turn of the same size was never put back; a
  swap first written on the opposite premise was caught by the desk's check before it shipped
  ([11 §1.5](11-drivers.md)).

## 2026-10-20 - W2.7 checked: AMD's encoder live on two AMD GPUs

### Checked
- **On the development machine's AMD GPU** (RDNA 2, two compute units, beside the NVIDIA
  primary): ten minutes each of H.264 and HEVC from its monitor at 1920x1080 and 60 under moving
  content, read in place, no keyframe asked and no warning; ten minutes each from the host's own
  display rendered there at 1920x1080 and 120, read in place from its driver, one read caught half
  written in 142,800 pictures, at the switch to 120 Hz; ten-bit HEVC through the host's conversion
  from both ([impl-plan-windows.md](impl-plan-windows.md) W2.7).
- **Mid-session**: a switch between the NVIDIA's monitor and the AMD's, both ways, the guest kept;
  full chroma granted on the NVIDIA's monitor and dropped on a move to the AMD's; a bottleneck at
  70 % of the stream's rate -- 26 live cuts in a minute, no keyframe from any, 60 pictures a
  second at about 6 Mbit/s once settled; 5 % loss for 30 s recovered by resends alone; a keyframe
  after each frame dropped under a deeper bottleneck, decoding resumed each time; the AMD's driver
  restarted -- rebuilt on its new device in 2.1 s, the guest kept; the NVIDIA's driver restarted
  with the host's display on the AMD -- the stream stayed on the AMD, one rebuild of 0.3 s when the
  system put the display back at its saved mode, the guest kept; the lock screen and the unlock,
  no keyframe.
- **On a second machine with an AMD GPU alone** (RDNA 3, Radeon 780M): ten minutes each of H.264
  and HEVC from its panel at 2560x1440 and 120, read in place, and ten-bit HEVC; the backend's
  hardware checks there all pass, ten-bit HEVC 70.7 dB luma and 70.1 chroma.
- The library's demo, an established client on Windows, established clients on macOS, native
  and in a browser -- the browser's decode the same on the NVIDIA's stream as on the AMD's -- and
  on Android, H.264 and HEVC, three guests at once on the AMD's monitor with no keyframe asked;
  both CI jobs and the Linux bar.

### Measured
- The encode at p50 and p99: 4.0 and 5.2 ms for H.264, 4.1 and 5.3 for HEVC at 1080p60 on the
  RDNA 2 part, 3.0 and 5.0 at 1080p120 from the host's own display there; 3.5 and 3.9, 3.6 and
  4.0 at 1440p120 on the 780M, ten-bit 4.3 and 4.5.
- Against an established host on the same monitor -- the same client and content, one host at a
  time, the encode each reports -- at p50 and p95: 3.91 and 4.69 ms against 5.77 and 6.12 on the
  RDNA 2 part, 3.55 and 3.82 against 4.11 and 4.20 on the 780M.
- Composition to hand-over at p50 and p95: 0.93 and 1.6 ms from the RDNA 2 part's monitor, 0.06
  and 0.45 from the 780M's panel.

### Found
- On the RDNA 2 part beside an NVIDIA primary, some compositions finish a whole refresh late --
  5 to 10 % at 120 a second, 1 to 5 % at 60 -- in the device span of the host's conversion as in
  a read in place, so below the host; not seen on the 780M driving its own panel.
  *Corrected 2026-10-22:* the 1 to 5 % at 60, from the monitor's own duplication, is the host's
  frame clock against a panel slower than the primary, not the GPU: the system hands those
  compositions over within 0.15 ms at p99 (2026-10-22's entry). The 5 to 10 % at 120, from the
  host's own display rendered there, stands.
- Colour noise in 8-pixel squares at 1080p60 codes at about 23 Mbit/s whatever the target: a rate
  check needs content a rate can fit.
- A bottleneck at 40 % of the stream's rate stalls the stream for as long as it lasts -- the
  shared congestion controller rather than the encoder, which took every cut; not yet compared on
  the other encoder.

## 2026-10-19 - W2.7 built: AMD's encoder, reading the capture in place

### Built
- **AMD's encoder as a backend of its own**, on its own thread as probed; the full-chroma census
  narrowed to the captured output's encoder on both platforms; the encoder chosen by the captured
  output's GPU, the synthetic source taking the first GPU with one
  ([impl-plan-windows.md](impl-plan-windows.md) W2.7).
- **Eight bits read the capture in place**: the duplication's frame goes back, and the next is
  taken, only once the encoder's engine has nothing in it; the host's own display's buffer goes
  over once the system's write of it has finished, waited for on the processor, and each read is
  checked once the engine is done -- one the system had begun writing again counted and followed
  by a keyframe ([05 §2](05-host.md), [11 §1.6](11-drivers.md)).

### Decided
- **A ten-bit stream on an AMD GPU takes the host's conversion into P010**; eight bits keep the
  encoder's own ([05 §3](05-host.md) amended).
- **The duplication's image is read as given back** for the pictures encoded after a look found
  nothing new, as it holds while the desktop stays still: the first change after a still spell
  can show half written in one picture, corrected by the next.

### Measured
- Each codec and ten-bit HEVC through the library's decoder, worst luma 70-94 dB over 60
  pictures; the captured picture against BT.709 48 dB at 1280x720 and 960x540; the host's
  conversion through the encoder 60-66 dB; the encoder's wait 3.1 ms from submit to collect.
- A copy of the captured picture into a texture of the host's own: 0.47 and 0.83 ms of the
  integrated GPU at 1080p and 1440p, and 4.74 and 7.00 ms from queued to output, slower than the
  conversion (4.38 and 6.69) -- not taken.
- The host's own display read in place under a load at 120 refreshes: no read caught in time; 19
  of 20 caught with each picture handed over 30 ms late.
- Live, a monitor of the integrated GPU at 1920x1080 and 60 a second under colour noise:
  composition to hand-over 8.15 ms at p50 with the duplication's frame held until the next look,
  0.88 ms once it goes back as the loop collects -- as through the host's conversion (0.89) --
  and the encode 4.0 ms at p50 for H.264 and 4.2 for ten-bit HEVC.

### Found
- The encoder takes BGRA into Main10 without an error and writes every level at the eight-bit
  scale; its conversion's matrix is BT.709 whatever profile it is told, the range alone following
  the statement.
- A duplication's frame held across a composition delays the system's copy of the next picture
  by a whole period of the compositor's clock, so a frame read in place goes back as soon as the
  encoder is done with it.
- Ending AMD's encoder after its device was removed -- the GPU's driver restarted under a
  stream -- crashed the host inside AMD's driver. The encoder is now let go unended when its
  device is gone, and the stream rebuilds on the GPU's new device in 2.1 s, the guest kept.

## 2026-10-19 - W2.7 probed: AMD's encoder, and it converts what it is given

### Decided
- **On an AMD GPU the encoder takes the captured picture as it is** and converts it in its own
  hardware ([05 §3](05-host.md) amended): no conversion targets on such a stream, the duplication's
  frame held until the next acquire, the direct frame's freshness check after the picture's
  collect, a buffer found written again then counted and followed by a keyframe
  ([05 §2](05-host.md), [11 §1.6](11-drivers.md)). Every other encoder keeps the host's conversion.
- **The encoder's own thread waits for each picture** and hands it to the loop, which sleeps on
  that; **latency-constrained variable rate** within the buffer the NVIDIA encoder uses, the
  largest picture bounded by it; the access-unit delimiter and the forced picture type written with
  every picture ([impl-plan-windows.md](impl-plan-windows.md) W2.7).

### Measured
- On the development machine's integrated AMD GPU, paced at 60 or 120 a second: 1920x1080 in 2.9
  ms and 2560x1440 in 4.9 ms, both codecs; four in flight, about 370, 215 and 100 pictures a second
  at 1080p, 1440p and 4K. The encode takes RGB at the same cost as NV12; the host's conversion took
  0.55 and 0.97 ms of the same GPU and 1.4 to 1.8 ms from queued to output.
- A wait on the picture returns with it, 7 us later through a thread of the encoder's own; the
  runtime reads how long a call may wait only when the encoder is made.
- With a noise scene change every sixty pictures at 10 Mbit/s, latency-constrained variable rate
  held 1.0-1.25 times the target, the scene change 2.6 times the buffer on HEVC and 9 on H.264,
  every other picture under it once the largest picture was bounded; peak-constrained variable rate
  let the scene change reach thirty times the buffer and the rate two and a half times the target.
- The low-latency usage's alternative holds a picture back a whole frame, 18.7 ms at 2560x1440 and
  60 a second.

### Found
- An access-unit delimiter is written by default, and only a value written with each picture
  removes it; a forced picture type stays on a surface submitted again until it is cleared.
- The parameter sets state no reordering on both codecs and ride every keyframe and nothing else;
  ten bits from P010 decode as their source.

## 2026-10-19 - W2.7 planned: AMD's encoder on Windows

### Decided
- **AMD's encoder joins NVIDIA's on Windows** ([impl-plan-windows.md](impl-plan-windows.md)
  W2.7): AMD's own runtime on the D3D11 device of an output the AMD renders, a monitor or the
  host's own display, in H.264 and HEVC and ten-bit HEVC where the part codes it, fed by the
  host's own conversion; the encoder follows the captured output's GPU. A probe of the runtime
  comes before any of it is built, and the checks that need an AMD GPU alone run on a second
  machine with nothing installed there.
- **The full-chroma census asks the encoder of the output being captured**, on both platforms
  ([00 D7](00-overview.md) amended): a move onto an output whose encoder cannot code full
  chroma drops it at that rebuild and keeps the screen ([05 §6.1](05-host.md)), so asking every
  encoder the host could select only refused full chroma on machines that mix the two.

## 2026-10-19 - the browser pipe's figures and its deadline, as the native pipe reads them

### Fixed
- **The delivery deadline runs on delivery.** The session called a message undeliverable
  once it had been queued for the deadline and put on the wire, whatever the association
  delivered meanwhile, so a deep queue draining slowly on a policed path ended the guest with
  a line saying nothing had been acknowledged: eighty pictures onto a path carrying one record
  a tick, a picture delivered about every third of a second, read undeliverable at fifteen
  seconds with forty-six delivered and the last of them a tenth of a second earlier. The rule
  is the native one now, something queued and nothing delivered for the whole of the deadline,
  the stamp refreshed by every delivery and by every poll that finds the queue empty. It also
  reaches a message the association has not put on the wire, which the old rule could not:
  the event that says a message was sent is seen only when the output is polled, so a queue
  nothing was ever asked for read as alive for ever.
- **The streams are not interleaved, and the protocol document said they were.** The
  association sends one message at a time and takes turns between streams at message
  boundaries, so control and sound wait for the video message in flight and for no more
  than that; the stream priorities take effect only when both ends negotiate the
  interleaving extension, which this host does not advertise and the browsers in use do not
  enable. [01 §14.2](01-protocol.md) says so now, and the host logs what the association
  negotiated, the interleaving and the peer's implementation as the association detects
  it, on the line that says the association is up, so a live run states it.
- **The round-trip minimum is sampled per delivery, and both figures read zero before
  one.** The session pushed the association's smoothed estimate into the minimum's window on
  every poll, and the loop polls on every pass, so the window spanned milliseconds and the
  minimum read the estimate: the gradient between them, which is the queue building and
  the reason the minimum is read at all, read zero on this pipe. It also reported the
  association's starting value, its initial timeout of 500 ms, as the round trip until the
  first sample. The estimate is sampled into the window once per delivered message now, and
  both figures read zero until the first delivery, as the native session's do.
- **The association's timeline follows the session's clock at every call that carries
  it.** The association keeps a timeline of its own and moves it only when told; the session
  told it on the housekeeping pass alone, which the shell runs after it has fed the pass's
  records. So an acknowledgement was timed at the previous pass's reading, and a message the
  application queued after a quiet interval was stamped with the pass before the wake: a
  round trip measured between those two readings was short by the receive wait, up to the
  shell's longest wait of 50 ms when the link was quiet, and the first acknowledgement after
  a quiet interval, timed at zero, was discarded, so the estimate stayed at the association's
  initial timeout of 500 ms. Every call that carries the clock passes it on now, and the
  seam gained `woke`: the shell reports its reading to the media half before it pulls the
  application, so what the application queues is stamped with this pass. The native session
  stamps nothing at the queue and ignores it.
- **A picture the association is still releasing no longer reads as stale.** The pressure
  synthesized for the controller on the browser pipe counted whatever a queued message had
  not yet put on the wire as stale at once, the way the native scan counts a fragment the
  shell left in the ring. The two are not the same thing: natively the shell empties the ring
  within the pass, so a fragment left behind means the path refused it, while the
  association's window grows only while it is kept full, settles at about one picture on a
  sender that offers one picture per frame interval, and holds the rest of every larger
  picture back for a round trip or two. Every picture past the window read as mostly stale at
  the instant the host sampled it: a 100 KiB picture queued a moment ago on a clean pair read
  82 of its 86 fragments stale. The unsent remainder now counts only once its message has
  waited in the association longer than the level's threshold, which is what the threshold
  means on the native pipe too. On the simulator's policed link the figures are unchanged,
  4108 fragments at the peak with 4047 stale, because there every message waits far longer
  than that. This fits the loopback ceiling recorded in [05 §5](05-host.md) and is its
  likely mechanism; whether the rate now reaches the page's ceiling there is a live run to
  make.

### Testing
- A picture larger than the association's initial window, queued on a pair that exchanges
  nothing more: fresh, its window is the whole picture and its stale count zero, which read
  82 before the fix; polled past the threshold, what is still unsent is stale.
- An acknowledgement that arrives 210 ms after the message it answers, with nothing having
  read the client's clock in between, sets the round trip to 210 ms; before the fix the
  estimate stayed at the initial 500. A message queued at a wake 40 ms after the last pass,
  acknowledged 210 ms later, measures 210 and not 250.
- Eighty pictures onto a path carrying one record a tick stay alive through the twenty
  seconds they take to cross, which read undeliverable at fifteen before; one message queued
  with nothing crossing reads alive until the deadline and undeliverable at it, which read
  alive throughout before.
- Before the first delivery both round-trip figures read zero, which read 500 before; eight
  rounds at 250 ms then eight at 390 with a hundred polls between each leave the minimum at
  250 beside an estimate that rose past 300, where before the minimum followed the estimate.

## 2026-10-18 - the client's encode and decode figures, each what it says

### Fixed
- **The stream's encode figure is the video's alone.** An established host sends its sound's
  encode time on the same opcode as the video's, as kind 2 naming stream 0, every hundred sound
  packets, and the client took it as stream 0's: status, and the demo's title, read the sound's
  figure -- zero from some hosts -- until the next video report. Kind 1 alone is the stream's
  now; a test sends a kind-2 zero, and two kinds the client does not know, after a kind-1
  figure.
- **An NVIDIA picture read back to planes is timed decode and copy apart.** Decoding into the
  backend's own surfaces, the copy into the application's memory returns only once it is done,
  the decode it is queued behind included: the decode thread spun through both, and both were
  filed as the read-back, the decode reading about 2 us on every such picture. The decode is
  waited for first now, asleep, then the copy. Four alternating rounds of 1,140 pictures, the
  take at the median: at 2560x1440 H.264 and 120 pictures a second, CPU 1.03-1.09 -> 0.41-0.42
  ms and wall 1.04-1.10 -> 1.08-1.09 ms (the wake, about 20 us); at 3840x2160 and 60, CPU
  2.40-2.50 -> 0.83-0.84 ms, wall 2.41-2.51 -> 2.46-2.48 ms, and its p95 6.7-9.9 -> 3.9-7.0 ms.
  What the host is told was the sum and is unchanged: live against an established host, the two
  builds alternated three times, it and arrival to present moved by less than run-to-run
  noise (11 us and 0.05 ms on the medians). The decode tests assert the split from 720p up.

### Corrected
- The newer decode entry points are not the 610 series' alone: on Windows 596.49 has them and
  576.88 does not (10-client §5.2, impl-plan-windows W1.5).

## 2026-10-18 - W2.5 closed: the reboot, and a session's end left silent

### Checked
- A reboot with the service installed: the service started at boot and its host in the logon
  screen's session within milliseconds; a guest streamed the logon screen before anyone signed
  in, and the sign-in through it stayed in that session, so the guest was not moved.

### Known and deferred
- **A host ended with its session tells its guests nothing.** At a logoff, and at a shutdown,
  whose sessions end before any service hears of it, the host goes with its session and each
  guest waits for its own timeout; the established host, a windowed program, hears its session
  ending through its window and tells its guests the host shut down. The system's console
  notices of a logoff or a shutdown reach services alone -- a host listening for them heard
  nothing at a logoff -- and this host has no window. Left until the host has a window of its
  own, or the Windows tray.

W2.5 is ticked.

## 2026-10-18 - W2.5: what a guest is told, measured; an ordinary user refused

### Decided by measurement
- **A guest is told when its host ends and the host lives on**: three established clients, each
  run through a service stop with the status and a host ended without a word. Told, each showed
  that the host closed for a login or logout event and to reconnect, within a third of a second.
  In silence, each stalled on a slow network notice, then ended on its own timeout with an
  error. None reconnected by itself either way, so the status gives the same reconnect with the
  real reason, sooner.

### Checked
- As a local account outside the administrators, on the development machine: the configuration,
  its log and the device identifier unreadable; the configuration folder neither listable nor
  writable; no file could be placed beside the programs or the driver package, the program not
  opened for writing, the service's registry key not opened for writing, and the service not
  stopped; the host process not opened to take its handles, to end it or to read its memory.
- A guest whose account the signaling service seats without the keyboard: its keys arrive and
  none is typed, and an established client offers it no attention chord.

## 2026-10-18 - W2.5: a job for each host, and a host that ends while waiting for a display

### Fixed
- **A host started in another session ran outside the service's job.** A job holds the
  processes of one session, the one its first process ran in, and the service made one job for
  its whole life: every host after a change of the console's session failed to join it, and a
  service ending then would have left that host running beside the next service's. Each host
  now gets a kill-on-close job of its own, closed once the host has gone, and a host that cannot
  be put in its job is ended before it runs.
- **A host asked to end while waiting for a display outlived the request.** A change of session
  can take the host's display away a moment before the service asks it to end, and the wait
  that follows ran for up to twenty seconds without looking at the request, trying to plug the
  host's own display meanwhile; the service ended it at its bound and the guests waited for the
  new host the whole time. The wait now ends as soon as the host is ending. The same wait on
  Linux does not look either; there the service manager's own stop timeout covers it.

### Checked
- On the development machine, with a second local account: a user switch both ways and that
  account's logoff while a guest streamed -- the guest told the host is changing at each switch,
  the logoff's host ended with its session and a new one on the logon screen a second later, the
  user's session brought back through the guest; then the service killed while the host was in
  the other account's session, the host gone with it within a second and a half and one new
  host after; then three round trips of switches, each old host gone within 0.34 to 0.70 s of
  the request, none ended at the bound, and nothing flickering at the desk.
- The firewall on with no rule for the installed program: a guest on the network and one over
  a mobile network both connected directly, with no prompt.
- The host's tests (199), the daemon's (27), clippy and formatting.

## 2026-10-18 - W2.5: the attention policy read before it is written

### Fixed
- **A locked policy key was refused at its opening, not at the write.** The service opened the
  key for reading and writing at once, and a registry key's access is checked when it is opened,
  so a key a policy had locked against the system account failed there: the refusal named an
  unopened key rather than the policy, and a locked key whose value already allowed services
  refused a call it should have made. The key is now opened for reading; a value that allows
  services is called through with nothing written; only otherwise is it opened for writing, and
  a refusal there is the policy's. Each line carries the value read, and a value not put back
  is said.

### Checked
- On the development machine, through a seated guest, with the system account denied writes to
  the policy key alone: the value absent, the chord refused naming the policy and nothing
  raised; the value set to allow services, the call made, the secure screen captured, and the
  value left as it was.

## 2026-10-18 - W2.5: the driver on a machine without one, and the log's rotation

### Fixed
- **An install on a machine with no display device failed.** The device was asked for by a
  bare name, which the system takes only with the flag that numbers it, so the device was never
  made and the whole install stopped before the service was registered. The root device is now
  made as `ROOT\LOWLATVDD\NNNN`, only when no device carries the hardware id (any other failure
  had added another device each time), and removed again if its driver then fails.
- **A driver that cannot be installed no longer fails the install**: the setup is never
  interactive, so a package the machine does not trust is refused rather than asked about at the
  desk, and the install goes on with a line, as the plan has it.
- **The log never rotated.** The service holds its handle while it renames the file, and a
  rename needs every open handle to share deletion; the handle now does.

### Checked
- The rotation's cause as a test, broken once (error 32, the sharing violation) and restored;
  the daemon's tests (Windows 27), clippy and formatting. The driver's path needs the machine:
  an uninstall removes the device, and the install after it takes the new path.
- On the development machine, with the end request and kick fixes installed and a stock client
  seated on the network:
  - the service stopped: the guest told the host system is changing and gone 275 ms later, the
    stop done in half a second, and the client showing that status;
  - the host killed: a new one two seconds later; the client, told nothing, stalled as on a slow
    network, so the status is kept -- either way the person reconnects;
  - a remote desktop connection: the console's new session served by a new host started a third
    of a second after the old one was asked to end, the lock screen streamed and signed into
    through the guest, and the host following the user's session back to the console;
  - the attention chord from the guest: the service's call, the secure screen captured, and the
    policy value absent again after;
  - the listing: the computer's name, `"OS": "Windows"`.
- Not yet: a logoff, a reboot, the uninstall, a guest without the keyboard permission, and a guest
  over the internet.

### Decided
- **The secure attention policy keeps its per-call form**: a value a policy sets on a key the
  system account may write is raised for the length of the call like any other; only a write
  the system refuses is taken as policy and refused.

## 2026-10-18 - W2.5 reviewed after the checks: the host after an end request, and the kick

### Fixed
- **The end request outlived the host it was meant for.** The event is manual-reset and every
  host inherits the same one, and nothing cleared it, so after the first request each new host
  ended the moment it started and the service then left the console without one. It is cleared
  before every launch. The checks so far never started a host after a request: each began with
  a fresh service or a killed host.
- **A host that ended because it was asked to was taken for one with nothing to do**, which
  stays down until the console moves; a console that read none for a moment and came back to
  the same session lost its host for good. Such an exit is now followed at once. A host ended
  with its session is followed at once into a console that moved, and after two seconds into
  one with the same number, since the number alone cannot say the session is new.
- **The guests were never told the host is changing.** The status went to each guest's thread
  and the host returned at once, which stopped those threads before they sent it. The host now
  waits for each kicked guest to end, up to one second, with a line counting how many did.

### Checked
- The decision table's new cases, each broken once and failing; the daemon's tests (Windows 26,
  Linux 40); clippy and formatting on both.

### Not run
- The machine checks named under "W2.5 checked on the machine" below, which these fixes are
  for; also the uninstall and the end request with a guest seated.

## 2026-10-18 - W2.5 checked on the machine: the service, install and the fixes

### Checked
- Install from the staged folder, elevated: the programs and the driver package under the
  program-files directory, the program-data folder and `lowlatd.env` owned by Administrators
  and readable or writable by the system account and Administrators alone (an ordinary user's
  read and create both refused), the service automatic as LocalSystem, the driver updated, and
  the service running.
- Install again over the running install: stopped, replaced, running.
- Not logged in: one host start in the console session, its one line, exit 0, no restart.
- The host killed: back two seconds later.
- The service killed: the host went with the job, and the service manager started the service
  again.
- The service stopped and started: the host asked to end and left cleanly; a new host after.
- The secure attention call from the service's account: `SoftwareSASGeneration` absent, set to 1
  around one `SendSAS` call, absent again after; the secure screen shown at the desk, and the
  input desktop refusing a session process (`Winlogon`) while it was up. The path from a guest
  through the host's event remains, as does the keyboard and managed-policy refusal.

### Fixed
- **The install did not copy the driver's folder**, so the staged package was never installed;
  it now copies `driver\` beside the program and installs or updates it.
- **The stop passed the access right where the control code belongs** (`SERVICE_STOP` instead
  of `SERVICE_CONTROL_STOP`), so an install over a running service never stopped it; both stop
  paths now send the control.
- **The copies retry briefly** while a stopped service's image unmaps: the service is reported
  stopped a moment before its process ends.

### Not run
- A logoff, a remote desktop connection, the chord, the advertisement with a real session, a
  guest on the LAN and one over the internet, a reboot, and D1's measurement: each needs a
  session, clients or a reboot.

## 2026-10-18 - W2.5 built: the service, the install and the chord

### Built
- **The service role** (`lowlatd service`, under the service manager): a synchronous loop that
  reconciles on every pass -- the console's session, the host's session and how it last exited --
  with the decision table tested without a service manager. It starts one host in the console
  session, a failed exit is restarted after two seconds, a clean one waits for the console to
  move, and an end request gets five before the job is used.
- **The launch**: the service's own token moved to the console session, `winsta0\default`, no
  window, a kill-on-close job, and an inherited append handle for the host's output. A failed
  exit is observed through the process handle, not a snapshot.
- **The two events**, unnamed and inherited by that host alone: the service's request to end
  (the host tells each seated guest the host system is changing) and the host's request for the
  secure attention call. The host clears their inheritance when it takes them.
- **The chord**: the host asks for a guest with the keyboard permission; the service sets
  `SoftwareSASGeneration` around one `SendSAS` call, writes back the value it found, deletes it
  when it was absent, and refuses when a managed policy denies the write.
- **`lowlatd install` / `uninstall`**, elevated: the programs under the program-files
  directory, the program-data folder and configuration given an explicit owner and access list,
  the service registered automatic with a two-second failure restart, the display driver's root
  device and package installed or removed, and the configuration kept on uninstall.

### Still open
- The machine checks C5-C18 and the measurement D1 decides; W2.5 stays unticked until they
  pass. A guest told of a service stop is told the host system is changing (one end event, not
  the shutdown status the review named).

## 2026-10-18 - W2.5 in part: the host's Windows face and its login

### Built
- **The advertisement on Windows** says `Windows`, the system's major version as
  `RtlGetVersion` reports it, the platform's word `windows`, the computer's name, and a
  random 32-hex device id drawn once from the one entropy source and kept beside the
  configuration, so a public listing is not a fingerprint of the machine.
- **The two lines that named Linux paths and privileges** are worded for the platform they
  run on: where the configuration file is and how the login is obtained, and that capture
  needs the console session rather than a Linux capability.
- **The configuration file's format** is one parser in `lowlat-common` (`KEY=VALUE`, `#`
  comments, the first `=` splitting, CRLF accepted), and `packaging/lowlatd.env.windows`
  is the template.
- **The login tool learns Windows** ([05 §7.3](05-host.md)):
  `%ProgramData%\lowlat\lowlatd.env`, the elevation check, and the service restarted
  through the service manager, its waits bounded. Python remains a prerequisite there.
- **`scripts/stage-windows.ps1`** builds the folder install copies from: the host, the
  display controller, the driver's package when one has been signed, the login tool and
  the template.

### Still open
- The service role, install and uninstall, and the chord's call; W2.5 stays unticked, and
  the README's Windows row says in progress until they land.

## 2026-10-17 - W2.5 reviewed: the service

### Decided
- **The service decides on every pass** -- the console's session, the host's and how it last
  exited -- and starts a new host only once the old one has gone; **a clean exit is not
  restarted**, so a host that is not logged in stays down until the console's session changes or
  the service starts again ([impl-plan-windows.md](impl-plan-windows.md) W2).
- **Two events, inherited by the host alone**: the service's request to end, and the host's
  request for the attention chord. Nothing is named, so no other process can signal either.
- **Install copies the programs into the program-files directory** and protects the program-data
  folder explicitly, since a program the system account runs must be writable by administrators
  alone and the folder's default lets any user plant the host's configuration; the display driver
  is installed and removed with the service ([07 §10](07-platforms.md)).
- **The policy for the attention chord is set around each call**, the value found put back, not
  by install and uninstall ([05 §7.3](05-host.md)).
- **What a guest is told when its host ends at a change of session is decided by measurement**:
  a host ended with its session can say nothing; where the old host lives on, telling each guest
  the host system is changing stays only if every established client handles it at least as well
  as silence.
- **The login tool learns Windows**: the program-data configuration and the service manager;
  Python a prerequisite there.

### Found
- The host on Windows advertised itself as a Linux machine, named for nothing, with no version or
  identifier, reading files only Linux has; it advertises Windows, the computer's name, the
  system's version and the machine's identifier at the build.
- An ending host told its guests nothing, and on Windows it could not be asked to end: it stopped
  only on a console's interrupt, which a process the service starts never receives.

## 2026-10-17 - W3.7 built: the review's fixes

### Changed
- **The virtual displays' answers** (minor 30, [06 §3c](06-api.md)): `lowlat_vdd_plug` and
  `lowlat_vdd_set_mode` fill `out` on `LOWLAT_ERR_VDD_NOT_READY` with the monitor as it stands,
  so a plug that asked for no slot learns its slot; `lowlat-vdd` and `lowlatd display` name it.

### Fixed
- **A plug the system's display configuration refused stayed plugged**, and when marked to come
  back, came back at every start of the driver; it is unplugged again with its line in the file.
- **An unplug whose file could not be written brought the monitor back** at the driver's next
  start: the line is now removed before the monitor.
- **Another vendor's virtual display counted as a real one** when deciding whether an
  arrangement may be saved, if it reported DisplayPort or HDMI; the kernel's word on its adapter
  decides ([11 §1.5](11-drivers.md)).
- The driver handed the system a monitor's description by the address of the value holding it,
  right only by the compiler's choice of layout; it hands over the bytes themselves.
- The driver counted pictures skipped with a plain comparison of frame numbers, which wrap; it
  counts across the wrap.

### Checked
- On the development machine: the driver's process admits its own identity alone, so another
  service of the account it runs as is refused it ([11 §1.2](11-drivers.md)); a panel on HDMI read
  as real and this driver's DisplayPort display as virtual by its adapter; after the driver was
  installed again, a monitor's name read back by the system; an unplug held by a busy file leaving
  the monitor and its line in place, and with the old order reproducing the fault. Each fix's own
  test broken once. The refused plug's unplugging is built but could not be forced here.
- The Windows bar: fmt and clippy clean, tests 1364 passed, none failed; the Linux bar clean,
  tests 1373 passed with the two that need a `localhost` answering on both families, which the
  test machine's lacks.

## 2026-10-17 - W3.6 built: the controller on its own

### Added
- **`lowlat-vdd`**, the display driver's controller as a program of its own
  ([11 §1.9](11-drivers.md)): the commands `lowlatd display` takes -- list, add, hold, remove,
  mode, modes, gpu, pointer, edid -- through the same code, for a machine that runs no host.
- **A library carrying the virtual displays alone** ([06 §3c](06-api.md)): `lowlat.dll` built
  with neither the host nor the client, the C interface for an application that wants displays
  and nothing else. The ABI's gates build one in a target directory of its own and link a program
  against it as an application does.

### Changed
- **The driver's files are named `lowlat-idd`** ([11 §1.1](11-drivers.md)): `lowlat_idd.dll`,
  `lowlat-idd.inf`, `lowlat-idd.cat`, so the program and the driver never write one debug symbols
  file. The device's hardware ID and service are unchanged; `scripts/vdd-install.ps1 -Remove`
  finds the driver's packages under either name.
- **The names a person sees** are capitalized: the adapter "Lowlat Virtual Display", the provider
  "Lowlat", and each monitor's EDID name "LowlatDisplay" ([11 §1.3](11-drivers.md)). The driver
  that brings the EDID makes every slot a new monitor to the system once.

### Fixed
- The driver's package was dated with the local date, a day ahead of UTC for hours after local
  midnight east of Greenwich, when the verifier refused it; it is dated in UTC, as its version
  already was.
- `lowlatd display modes remove` said "removeed", and that displays plugged after would list the
  mode it removed.
- The Windows plan and 11: stale statuses, the frame thread's priority, and requests during a
  replug said to be coalesced where they are refused as busy.

### Checked
- On the development machine: every command through `lowlat-vdd` and `lowlatd display` alike on
  the installed driver, the same lines from both, an unlisted mode by a replug included; the
  library's gate failing with the client half forced in and with no half at all; the driver and
  the program built together with no collision; the package signed, catalogued and valid, dated
  in UTC; installed over the driver it replaces in 1.2 s with no reboot owed, a kept monitor
  plugged again by the new driver and read by the system as "LowlatDisplay" on "Lowlat Virtual
  Display". The old library stays in the system's folder for user-mode drivers, loaded by
  nothing.
- The Windows bar: fmt and clippy clean, tests 1362 passed, none failed; the Linux bar clean,
  tests 1372 passed with the two that need a `localhost` answering on both families, which the
  test machine's lacks.

## 2026-10-17 - C11 built: the relay over TCP

### Added
- **A relay attempt may reach its relay over TCP** ([03 §7.4](03-connectivity.md)):
  `relay_carrier` in `lowlat_client_config` and `lowlat_relay_carrier` (minor 29,
  [06 §3b](06-api.md)); a TCP attempt opens no datagram socket; a refused connect or an end before
  the allocation is the relay unreachable, an end, reset or stall after it the relay lost; a clean
  leave writes the release before the stream closes. The demo takes it from
  `LOWLAT_RELAY_CARRIER`.
- **The stream on the loop's wait** ([02 §5-§6](02-io-shell.md)), both platforms: messages found in
  place and everything ahead of the stream's end handed out before it; a pass written a staging at
  a time, nothing taken from the core while a write is unfinished, a write stalled five seconds
  ending the stream; zero allocations per message both ways.
- **The core over a stream**: channel data padded, each message framed from its length, nothing
  re-sent and no timer armed by an awaited answer, a refusal that verifies but names no code read
  as refused. Fuzzed.
- **A stream leg in the simulator** and the relay's stream listener written from the
  specification ([08 §4](08-testing.md)); the client's real loop against that relay on loopback.

### Measured
- **The live gate**, ten minutes each with motion, beside UDP through the same relay: through a
  relay on the host's machine, TCP at UDP's rate (9.30 against 9.35 Mbit/s) and round trip (24
  against 23 ms) with about ten times the recovery traffic; through a public relay service, the
  host's rate down to 40 percent (port 3478) and a third (port 80) of its UDP rate, the round
  trip's 95th percentile up 54 to 65 ms, about 2,000 timeout resends against none. Every session
  held at 24 pictures a second ([impl-plan-client.md](impl-plan-client.md) Phase C11).
- **The stream is marked on the wire**: every segment to the relay carried the audio-video class.
- **The simulator's storm**: a minute of media with a deployed relay's stops against the same
  minute without them -- 666 more datagrams from the host, 339 duplicates, 356 drops at the relay,
  the round trip doubled, every message delivered.

### Found while building
- A sender's bounded queue that counts what a moving stream holds in flight drops a keyframe's
  burst on a clean link: the simulator's bound now holds only behind a stop.
- A stream's end read with more than a drain's worth of messages still held dropped the rest; a
  staging that filled ended the pass with the core's output still waiting. Both fixed before the
  stream landed.

## 2026-10-17 - C11 planned: the relay over TCP

### Decided
- **The client may reach its relay over TCP where UDP is blocked** ([03 §7.4](03-connectivity.md),
  [00 D15](00-overview.md) amended): the allocation and the host's leg stay datagrams, so the host
  cannot tell. The carrier is the attempt's (`relay_carrier`, minor 29, [06 §3b](06-api.md)); the
  library never moves from one to the other by itself, and TCP is the application's last rung.
- **TLS is not offered**: the media is encrypted end to end and every relay request carries its
  own integrity, it measured no better than TCP on the same leg, and a TLS stack inside the
  boundary is what D3 keeps out.
- **The stream is a socket of the loop, not a second loop** ([02 §5-§6](02-io-shell.md)): one more
  descriptor in the Linux poll, its own key on the Windows port; no new dependency; no buffer
  sizes; one fixed receive buffer parsed in place.
- **Over TCP nothing is re-sent** and no awaited answer arms a timer; channel data is padded to four
  bytes; a refusal that verifies but names no code is a refusal.

### Measured
- A steady 14.4 Mbit/s through a public relay service to the client: over UDP nothing lost; over
  its TCP leg 0.65 to 1.87 percent lost and stalls up to half a second, with the stream
  retransmitting nothing -- the service sent four segments a round trip for about 300 ms at a time,
  and paused outright, dropping what it could not hold. An explicit receive buffer made no
  consistent difference, and the client's reader pausing 600 ms lost nothing.
- Through a relay on an established host's machine, its TCP leg carried the same rate as cleanly
  as UDP; the machine's router forwarded the relay's port for TCP as well.
- With an earlier implementation of the carrier, sessions to that host through the public service:
  over TCP and TLS, duplicates (95-110), late arrivals (58-99) and the host's resends (239-342) in
  ninety seconds, the loss over thirty seconds peaking near 1 percent; over UDP, none.

## 2026-10-17 - W3.3 measured: the direct frame against the duplication

### Changed
- **The display driver's frame thread runs above normal priority** ([11 §1.1](11-drivers.md)):
  after the acquire, the fence's signal and flush ran late beside busy threads of its own
  priority.

### Added
- The comparison test writes each picture to `LOWLAT_RECORDS` when set, so the two sources can be
  timed from one reference outside it.

### Measured
- From the compositor's vblank to the encoder's input, interleaved blocks, hardware scheduling
  on: the direct frame at or below the duplication at every percentile at 1440p 120 idle and under
  one busy loop per logical processor, 0.06-0.10 ms ahead at p50; 1.0-1.5 ms ahead at p50 under a
  load's GPU pass of half a frame and more (3.5 ms with scheduling off); 0.8 ms ahead at 240 Hz
  loaded, the host's display the primary ([impl-plan-windows.md](impl-plan-windows.md), the gate).
- Before the frame thread was raised, under contention one picture in a hundred came 1.5 ms late
  on the direct frame alone.
- At light load the GPU lowers its clocks every few seconds; each change slows either source by
  ~1.5 ms for ~0.2 s, gone with the clocks held.

## 2026-10-16 - W3.5 built and checked: lifecycle and no monitor

### Added
- **The controller follows its driver** ([11 §1.8](11-drivers.md)): it closes its handle when
  the system asks for the device back or says it went, and when a request is answered that the
  driver's process ended; every call after answers that the driver is absent
  (`LOWLAT_ERR_VDD_ABSENT`, [06 §3c](06-api.md)).
- **The host's own display follows its driver**: plugged again on a new handle once the driver
  is back, also while a stream waits for a display.
- **A display listed under a GPU without the encoder is waited for** within the wait for a
  display, rather than refused at once ([05 §2](05-host.md)).
- **`wake_display`** (minor 28, `lowlat_host_config`, its last reserved byte) and `lowlatd
  --wake-display`: a stream wakes the display it captures as it starts with one pointer move of
  no distance; off by default.
- Hardware tests: a handle followed away from its driver, ended and restarted; the host's own
  display followed through its driver's end and restart.

### Fixed
- **A stream on the host's own display spun after its driver was updated**: the wait for a
  picture from the driver had no bound before the first picture, so a stream built before the
  new driver's first picture found no present at its start and was paced by the clock, which
  followed every tick that took nothing with another at once; and a driver whose process ended
  answered every wait at once. Both waits now run to the refresh ([05 §2](05-host.md)).

### Measured
- The driver's device restarted with a handle open and a monitor bound to it: through in 87 ms,
  the handle answering absent, a new one plugging again 178 ms after. Updated twice under a
  stream: installed with no reboot owed, the guest kept, about 0.9 s without pictures.
- The driver's process ended under a stream: back in 143 ms, the host's display plugged again
  214 ms after, pictures 0.6 s after, the guest kept. The host killed and started again: its
  display gone with it and plugged again by the new host 30 ms after its start.
- A guest arriving at the host's display asleep: nothing for 13 s with `wake_display` off, until
  one pointer move standing in for its first input brought pictures within a quarter second; with
  it on, pictures in the guest's second second, and the display held on past its timeout while
  the guest watched with no input.
- The host's display rendered on the integrated GPU and back under a stream: waited for 6 s and
  taken again, the guest kept, where the build before ended the guest at once.
- With a person and an established client on a laptop: the GPU's driver restarted, its rebuild
  landing in the integrated GPU's listing and waiting it out, the session kept; with both panels'
  cables out, the host killed and started again, the driver updated and the GPU's driver
  restarted, each survived; the lock screen and the secure attention screen unlocked through the
  guest; the machine put to sleep and woken to the lock screen on the host's display.

### Found
- **The lock screen and the secure attention screen are drawn on the primary display alone**: a
  guest watching the host's own display beside a lit panel sees black while they are up
  ([05 §2](05-host.md)); as the only display, the guest sees them.
- An elevation prompt's dialog is drawn on the primary display alone too, the other displays
  showing its dimmed backdrop; answered through the guest, its stream switched to the panel.

## 2026-10-16 - W3.5 reviewed: lifecycle and no monitor

### Decided
- **The controller follows its driver**, for every user ([11 §1.8](11-drivers.md)): it closes its
  handle when the driver is asked to be removed -- an open handle refuses the removal an update
  needs, which then waits for a reboot -- and when a call finds the driver gone; every call after
  answers that the driver is absent, and a new open is a new handle.
- **The host's own display follows its driver**: opened and plugged again whenever it went, also
  while a stream waits for a display, so an update, a restart or the driver's end costs the
  guests a rebuild ([05 §2](05-host.md)).
- **A display listed under a GPU without the encoder is waited for** within the wait for a
  display, rather than refused at once.
- **A setting wakes a sleeping display as a stream starts**, with one injected pointer move of no
  distance, **off by default**: a guest's first input wakes it otherwise.
- The logoff and the remote desktop connection are checked with the service (W2.5), each a change
  of the console's session; the host's end and a new host's start are checked here.

### Measured
- The GPU's driver restarted three times under a monitor of the display driver: the system put
  the monitor back on the same GPU by itself, under its new identity, 3.5 s after the old
  swapchain was lost twice and 17.5 s once; for about 1.5 s meanwhile the display was listed
  under the integrated GPU, where a rebuilding stream would have refused it.
- A display asleep kept its output and lost its pictures, the swapchain taken away about five
  seconds before the display was said to be off; the stream's request to keep it on did not wake
  it, and one injected move of no distance woke it in 170 ms ([11 §1.8](11-drivers.md),
  corrected).

## 2026-10-16 - W3.4 built and checked: the pointer from the display driver

### Added
- **The pointer in the frame section** ([11 §1.7](11-drivers.md)): the display driver publishes
  what the system says of its hardware cursor -- set up, visible, the shape's kind, size, pitch,
  hotspot and number -- under a sequence lock of its own, and a new shape's pixels under another
  before the state that names them, model-checked. The frame channel is at version 2.
- **The host's own display reads its pointer from the driver** and is read straight from the
  driver whenever the driver's frames can be taken, duplicated otherwise; its pointer's read
  follows the desktop that takes the input ([05 §8.2](05-host.md)).
- **A masked colour pointer that is a monochrome one in another form is drawn as one**, on both
  Windows sources.
- Hardware tests, as the system account: the pointer from both sources at once for each kind of
  shape, hidden and shown, off the display and back; the desktop that takes the input, the
  secure one by a person's Ctrl+Alt+Del; the host's own display's source as the system account
  and as a user.

### Measured
- Each kind of pointer the same to the byte from the driver and the duplication; the text cursor
  differs without the monochrome rule. The cursor's read 4 to 5 us at the median and 13 at p99
  with the pointer swept about 920 times a second.

### Found
- The secure desktop keeps the hardware cursor: the pointer there is the driver's, visible.
- A pointer over 256 is hidden on the duplication too, which keeps its last shape; the review
  said the duplication stays visible ([05 §8.2](05-host.md), corrected).

## 2026-10-16 - W3.4 reviewed: the pointer from the display driver

### Decided
- **The display driver publishes the pointer in the monitor's frame section**
  ([11 §1.7](11-drivers.md)): whether a hardware cursor is set up and visible, and the shape
  with its kind, size, row pitch, hotspot and the system's number for it, its pixels copied only
  when that number moves; each part under a sequence lock of its own, model-checked. The frame
  channel's version becomes 2.
- **The host's own display reads its pointer from the driver** in place of the duplication's
  frames, its position and show state as for any display, settled as before; the reading thread
  follows the input desktop whenever that read fails, since the frames need none
  ([05 §8.2](05-host.md)).
- **A masked colour pointer made only of black, white, clear and inverting pixels is drawn as
  the monochrome one it is**, since the system hands a display driver every monochrome pointer in
  that form; both Windows sources then draw the text cursor alike.
- **A pointer larger than 256 stays the system's to draw**: drawn into the pictures and
  reported not visible, so a guest takes it over until it shrinks.
- **The host's own display reads the direct frame when the driver answers**, the duplication
  otherwise, as decided at W3.3's review.

## 2026-10-16 - W3.3 built and checked: the direct frame

### Added
- **The frame page** ([11 §1.6](11-drivers.md)): one page per monitor, written once for the
  display driver and its readers -- the swapchain's generation, size, refresh, fence and buffers,
  and the latest picture -- under a sequence lock, every word an atomic, model-checked. The
  control interface's request for a monitor's frames, answered to any caller the device admits;
  the frame channel carries a version of its own, the control protocol staying at 2.
- **The driver's half**: the page made at the first request and kept for the driver's life; per
  swapchain each buffer shared once by an NT handle, read-only, and a fence of its device
  signalled after each acquire; each acquired buffer kept until the next acquire, so a reader that
  asks while the desktop is still is given the picture on the display.
- **The host's half**: the page taken out of the driver's process, which is checked to be the
  one that answered; the host's own display read straight from it as a second Windows source
  ([05 §2](05-host.md)), its buffers opened on the stream's device once each, the latest picture
  converted behind the driver's fence and converted again when the system may have written its
  buffer meanwhile, its refresh read with each swapchain. Run offline until W3.4 gives it a
  pointer.
- Hardware tests, as the system account: the source converting and encoding at the display's
  pace; a refresh changed alone settling the rate again; a late reader caught and a still
  desktop's last picture kept; two readers at once; the driver's process ending or its device
  restarting mid-stream; the comparison with the duplication.

### Changed
- The display driver's setup no longer asks a priority it never got: the setting chooses a shared
  pool, and a driver with a process of its own has none ([11 §1.1](11-drivers.md)).

### Measured
- Composition to the conversion done, offline, the direct frame against the duplication, ms at
  p50/p95/p99/max: 2560x1440 at 120, 0.608/0.767/0.820/1.326 against 0.661/0.833/0.870/0.924;
  3840x2160 at 120, 0.841/0.997/1.053/1.277 against 0.943/1.139/1.189/1.462; 1920x1080 at 60
  under a 120 Hz clock, 1.229/4.904/5.203/6.282 against 1.663/4.144/5.531/6.120.
- The frame thread's acquire against the picture's display time, at 120 a second under one busy
  loop per logical processor: at normal priority nineteen in twenty within 0.09 ms of the median;
  raised through the system's multimedia scheduling, one in twenty 1.4 to 1.6 ms later, a fifth
  late by up to 2 ms. It stays at normal priority ([11 §1.1](11-drivers.md)).
- After a restart of the machine: the device restarted twenty times mid-stream, nothing stranded,
  the output gone in 160 to 206 ms; the held picture's publication switched off, the first
  picture on a still desktop did not come, and on, it came at once; two readers waiting together
  each converted all 240 pictures, neither waiting more than 9.9 ms.

### Found
- A restart of the driver's device while a handle on it was open was refused, and left every later
  restart, and so every update, waiting for a reboot ([11 §1.8](11-drivers.md)). A driver whose
  process ends is started again about five times in a few minutes, not a sixth. *Corrected the
  same day:* an update still restarted the device onto the new driver; only a restart asked of
  the device alone waits for the reboot.
- An update restarts the other virtual displays' devices too, and one held open by its own
  software leaves the update waiting for a reboot, this driver restarted onto the new one all the
  same ([11 §1.8](11-drivers.md)).

## 2026-10-16 - W3.3 reviewed: the driver never waits for the host

### Decided
- **No hold** ([impl-plan-windows.md](impl-plan-windows.md) W3, [11 §1.6](11-drivers.md)): the
  display driver acquires, signals, publishes and finishes each picture as it would with nobody
  reading; the host converts the latest picture and checks after queuing that the buffer cannot
  have been written again, else converts the latest instead and counts it. The release fence, the
  bound and the claim are gone, and with them the driver's dependence on the host.
- **The frames are limited by the handles** ([11 §1.2](11-drivers.md)): the answer to a request
  for a monitor's frames is handle values in the driver's own process, usable only by a process
  allowed to take handles from it, so the driver answers anyone the device admits.
- **The duplication stays the host's path through W3.3**; the direct frame becomes the host's own
  display's source at W3.4, once it has a pointer, and the gate's comparison decides whether it
  stays. No configuration selects it.

### Measured
- On the development machine, a probe build of the driver and a reader as the system account in
  another session: the system's buffer is eight-bit BGRA, read by a shader, shared by an NT handle
  with no keyed mutex; three per swapchain, used in turn, at 2560x1440 at 120 and 1920x1080 at 60.
  The buffers and the fence taken from the driver's process opened on the reader's own device;
  1,790 pictures read in fifteen seconds, each the one published and none torn, with the wait on
  the fence and without (on one GPU with the scheduling in its driver, the reads ran after the
  composition either way). The driver's acquire to the reader seeing it 0.013 ms at the median,
  to four pixels read back 0.39 ms. Read late on purpose, every picture intact up to 24 ms after
  its acquire at 120 a second and none from 25 ms; at a 60 Hz mode none wrong up to 30 ms.

### Corrected
- [11 §1.1](11-drivers.md): the driver's process was said to be raised in priority. The setting
  that asks for it chooses a shared pool meant for input drivers and does nothing for a driver
  with a process of its own; the process runs at normal priority, measured.

## 2026-10-16 - W3.2 built: the host's own display, the pace at the compositor's clock

### Added
- **The host's own display** ([impl-plan-windows.md](impl-plan-windows.md) W3.2,
  [06 §3](06-api.md)): plugged at the host's start where the configuration names it as
  `virtual`, or allows it with `virtual_fallback` and nothing is lit, asked again each second
  while nobody is seated and at every build; bound to the host, in the highest free slot; held at
  the mode the host wants; sized as an owner arrives into an empty room, before its first picture,
  within that guest's largest picture; listed and asked for as `virtual`. Minor 27:
  `virtual_fallback` and `virtual_width`, `virtual_height`, `virtual_hz`, the last three moving
  the sound's half of `lowlat_host_config` (host applications rebuild).
- `lowlatd`: the setting on, `--no-virtual-fallback`, `--output virtual`; a guest's size relayed
  into the host's display's setting and a turn of it refused; a guest's rate passed to it
  unbounded; the guests told a new rate as well as a new output.
- The library's demo: `LOWLAT_RESOLUTION=WxH`, a size asked of the host's display.

### Changed
- **The pace and the deadlines' refresh are the compositor's clock**
  ([05 §2](05-host.md)): the pace the lowest of the rate asked, the output's mode and the clock,
  the deadlines on the clock, a change of either a rebuild; the rate asked is kept apart from the
  pace, so a rebuild settles again from it rather than from what the last display allowed.
- **An output is lit only with a monitor behind it**
  ([impl-plan-windows.md](impl-plan-windows.md) W3's configuration decision): where outputs are
  read and in the stream's check each second that its display is still there. The last monitor's
  cable pulled left its output on the desktop, so the stream served a still picture until a
  monitor arrived and `virtual_fallback` never found nothing lit; now the stream leaves it and
  the host's display is plugged.

### Fixed
- **A mode put after a replug was lost**: the monitor's arrival restored its set's saved
  arrangement after the mode was put, and an unsaved mode -- every bound monitor's -- did not
  survive it. The controller now puts the mode again while the system takes it back, within its
  bound ([11 §1.5](11-drivers.md)).
- `lowlatd display` on Linux answered no command line with a refusal rather than its usage, and
  the Linux build refused it as unused code.

### Checked
- On the development machine, the host as the system account with the library's demo as the
  guest: the display plugged by name 26 to 118 ms after the host started, streamed at 120 a second
  with a picture handed over 0.08 ms after its composition at the median, gone at the host's stop;
  an owner's 2560x1440 put in 163 ms and its first picture at that size; 3420x2148, which no
  monitor lists, by a replug in 201 ms, 622 ms with a program presenting on the display (more
  than three seconds and lost, before the fix); a guest's rate re-moding the display in 109 to
  116 ms; a mode set from outside put back in 119 ms; asking 144 paced at 120 and told; asking
  60, a picture 0.9 ms after its composition at the median and 1.4 at p95 (8.3 with the deadlines
  on the mode); an established host's own display at 144 paced at 120; the default `lowlatd` with
  the panels lit plugging nothing; the C# host at minor 27; nineteen deliberate breaks caught.
- At the desk, an established client on a laptop through `lowlatd`: its owner's 1366x768 put
  179 ms after the declaration, the first picture at that size; the settings panel's 1920x1080,
  2560x1440 and 1366x768 each put 121 to 127 ms after the request, the picture at the new size
  331 to 335 ms after; two turns refused with a line. The setting with the last panel's cable
  pulled while streaming: the dead output left 0.96 s after the pull, the host's display plugged
  113 ms later and streamed 0.27 s after that; the panel plugged back, the host's display stayed,
  the 60 Hz the arrival put back on it returned to the asked 30 in 154 ms.
- The Windows bar on the final tree: fmt and clippy clean, tests 1302 passed, none failed (on an
  earlier tree a port-mapping test unrelated to this step failed once,
  `a_stop_while_an_answer_is_awaited_leaves_nothing`, and passed thirteen times after); the
  Linux bar clean, tests 1319 passed with the two that need a `localhost` answering on both
  families, which the test machine's lacks.

### Found
- **The last monitor's cable pulled leaves its output on the desktop**, active and composed for
  nobody, with no event marking it -- a DisplayPort and an HDMI panel alike; with another
  monitor lit the same pull removes the output. Only the list of monitors under the output
  changes, and any monitor's arrival clears it. Nothing lit cannot be made from software: the
  system refuses a desktop with no output, and disabling a monitor's device leaves its output lit.
- Once, before the controller's fix, a kept monitor removed after two replugs left its path
  active with no monitor behind it -- an empty area in the desktop -- until the system's saved
  arrangement for the monitors connected was applied again. Not seen since, in two tries.

## 2026-10-16 - W3.2 reviewed: any virtual display streams as built, the pace at the composed rate

### Decided
- **The pace is the rate the desktop is composed at** ([impl-plan-windows.md](impl-plan-windows.md)
  W2, [05 §2](05-host.md)): the lowest of the ceiling, the output's mode and the clock the
  compositor reports, settled again at every change of the captured output's mode, its refresh
  included; the deadlines take their phase from that clock too. A ceiling below it is honoured.
- **The host's own display** (W3): plugged when the host starts -- the setting allowing it and
  nothing lit, or named -- and again whenever nothing is lit while it runs; the highest free
  slot; an owner's size clamped to that guest's largest picture and put before its first
  picture; its mode held against the system putting a saved one back; listed as `virtual`; off
  Windows nothing is plugged and `virtual` is refused.

### Measured
- The stream as built on the development machine, H.264 at 1920x1080 with a guest on the same
  machine: the host's own display and an established host's own virtual display each built on
  the GPU that renders them and delivered 120 pictures a second; composition to the
  duplication's hand-over 0.04-0.09 ms at the median, 0.075-0.52 at p95; the conversion 0.05 ms
  on the device; the encode 1.0-1.2 ms at the median.
- At a 144 or a 240 Hz mode under the 120 Hz primary, 120 pictures a second, while the stream
  said 144 and told its guest 144; a refresh change re-made the duplication and left the pace
  where it was. The compositor reported 120.001 Hz, to an unelevated process and to the system
  account alike.
- Ceilings of 60 and 90 on the host's own display at 144: exactly 60 and 90 a second, each
  picture taken 4.6 to 6.2 ms after its composition at the median; the same 60 on a 120 Hz panel:
  0.8 ms. The host's own display at a 60 Hz mode with no ceiling: 8.3 ms at p95, a composition
  late.
- The hand-over varied with the mode, in one session: at the primary's own rate about 0.5 ms at
  p95, at 144 or 60 about 0.13, at 240 unsteady. Recorded for the gate's comparison.
- Another monitor's arrival put a saved 3840x2160 at 60 back on the host's own display 0.1 s after
  it was set to 1920x1080 at 120.
- Established clients state their own screen's size as they join -- 3420x2148, 1920x1080,
  2454x1220, 2296x1080 and 3840x2160 among them -- and no largest picture.

### Found
- The library's demo switched outputs endlessly against a host with several: it moved on at every
  configuration message, which the host sends whenever its capture changes. It now moves only
  when its own chord asked.

### Corrected
- [impl-plan-windows.md](impl-plan-windows.md) W2: whether the stream as built takes a virtual
  display's output was W3.2's first check; it does.

## 2026-10-15 - W3.1: the controller

### Decided
- A kept monitor's arrangement is saved in the system's own store, as any monitor's is, so it
  comes back after a reboot where it was -- unless only virtual displays would be active; a
  bound monitor's never is ([impl-plan-windows.md](impl-plan-windows.md) W3).
- The controller's calls wait for the system, within about three seconds: the third half's
  stated exception to [06 §8](06-api.md).
- One GPU for every monitor: the file's, by vendor and device, else the first hardware GPU in
  the system's high-performance order; the host never names one.

### Built
- The driver's protocol at version 2: a plug's lifetime, restore and slot; a replug that adds a
  mode to one monitor and keeps its slot throughout; a reload of the file. Kept monitors belong
  to no handle. Monitors are reported as DisplayPort, as their EDID says.
- The file, `%ProgramData%\lowlat\display\displays.conf`: read by the driver at its start and on
  a reload as hostile input, written by the controller under a lock and replaced whole; the
  installer makes its folder, writable by users and readable by the driver's account.
- `lowlat-vdd-ctl`, the controller: it plugs and waits for the system, makes a monitor active
  itself when the system does not, reads the mode back and corrects one a saved arrangement
  overruled, and sets a listed mode through the display configuration and an unlisted one by a
  replug.
- The library's third half on Windows (minor 26): `lowlat_vdd_*`, `LOWLAT_FEATURE_VDD`, statuses
  -600 to -612 ([06 §3c](06-api.md)); the C harness drives it and its deliberate panic.
- `lowlatd display`: list, add, hold, remove, mode, and the file's modes, GPU, pointer and EDID
  ([11 §1.9](11-drivers.md)).
- A fuzz target for the file's reader.

### Checked
- On the development machine, from an unelevated shell and through the C interface: kept and
  bound monitors plugged, set to listed and unlisted modes, listed and removed; a bound monitor
  refused to another program and gone 7 ms after its holder was killed; a kept monitor back at
  its saved mode and place 7 ms after the driver restarted, and again after a reboot.

## 2026-10-15 - W3.0: the display driver and its package

### Built
- `lowlat-vdd-proto`: what the display driver and its controller share -- the control
  interface's version, plug, unplug and list, each slot's identity and EDID, the modes -- with no
  platform code, tested on every platform ([11-drivers.md](11-drivers.md)).
- `lowlat-vdd`: the driver, a Windows library the system's user-mode driver host loads: an
  indirect display adapter of sixteen slots, a monitor bound to the handle that plugged it, each
  swapchain's pictures finished at once, the hardware cursor set up, the log on the debugger
  stream.
- The frameworks' declarations generated from the driver kit's headers and committed
  (`scripts/gen-vdd-bindings.sh`); the kit restored by `scripts/fetch-wdk.py`, pinned by its
  digest; the package stamped, catalogued and signed by `scripts/package-vdd.sh`, the development
  certificate made and trusted by `scripts/vdd-test-cert.ps1`, the driver installed and removed
  by `scripts/vdd-install.ps1`. CI's Windows job fetches the kit and builds the driver.

### Checked
- On the development machine, Windows 10 22H2: the test-signed package installing silently with
  no test mode; a monitor plugged by an unelevated program, made active, and composing on the
  GPU the system named at 1920x1080 at 60 and 2560x1440 at 120; unplugged by a request, by its
  handle's close and by its process killed.

### Found
- A mode that asks for display bandwidth is never made active when the adapter declares no
  budget; the target modes ask for none.
- The system extends the desktop onto a plugged monitor by itself only in a set of monitors it
  has not seen; a set it remembers stays as it was. The controller makes a monitor active through
  the display configuration, never saved.
- The first swapchains after a mode is set are taken back at once while it settles; the driver
  ends each without a wait.

### Corrected
- W3's review said a virtual display's output sits on an adapter of its own, which the stream
  refuses; the system lists it under the GPU that renders it. Whether W2's stream takes such an
  output as built is W3.2's first check.

## 2026-10-15 - W3 planned: the host's own virtual display

### Decided
- The host's display lives with the host: plugged when a stream finds nothing lit and the
  configuration allows it -- off in the library's defaults, on in lowlatd's -- or when the
  output `virtual` is asked for, and unplugged by the driver when the host ends, so nothing
  keeps it alive ([impl-plan-windows.md](impl-plan-windows.md) W3).
- The driver is Rust in this workspace: its framework declarations generated once and
  committed, its callbacks never unwinding, and the channel's layout and handshake written once
  for both sides and model-checked. The driver kit is a pinned package; nothing is installed.
- A controller is the library's third half ([00 §D16](00-overview.md)): plug, unplug, set a
  mode, list; a monitor bound to the handle that plugged it and unplugged by its end, or kept
  until removed and restored at start from a file the driver only reads; nothing keeps a monitor
  alive by traffic; up to sixteen monitors, each a slot whose identity never changes; the control
  interface open to interactive users, the frame interface to the system account alone;
  `lowlatd display` for people.
- The drivers' design has a document of its own, [11-drivers.md](11-drivers.md): the display
  now, the input device's place reserved.
- The host's display is sized through the configuration ([06 §14](06-api.md)): the size an owner
  states as it joins an empty room, the stream's frame-rate cap as its refresh; a guest's later
  request relayed by the application, the last winning; a listed mode set without saving the
  arrangement, an unlisted one by replug.
- The frame contract made concrete: a hold ends at once with its swapchain, and a frame's time
  is the driver's acquire. Test signing in development, an open-source signing service for
  releases, from CI's build. The floor is Windows 10 1903.
- The gate runs after W2.5 on a machine with no monitor, and its comparison with desktop
  duplication decides the host's default path.

### Corrected
- W2's decision said desktop duplication serves a display another driver provides; as built it
  refuses every such output, since the GPU that renders one is another adapter. W3 delivers it.

## 2026-10-15 - The C# host on Windows

### Checked
- The C# host example (`examples/csharp`) builds unchanged on Windows against `lowlat.dll` and
  drove the library's host half end to end: the boundary offline, then live as an ordinary user
  with an established client on the LAN -- the desktop of either display, both codecs, sound
  and input, and the client leaving cleanly.

### Corrected
- `examples/csharp/README.md`: the shared library is built from the SDK crate, not the host
  crate, which produces none; the Windows lines added.

## 2026-10-15 - W2.4 built and checked live: sound on Windows

### Added
- **The desktop's sound on Windows** ([impl-plan-windows.md](impl-plan-windows.md) W2.4,
  [05 §9](05-host.md)): a loopback of the default output, or a named one, read on the system's
  own event, with a stream of silence started once on the same output so that a quiet room
  keeps the device's clock. The system's sound interfaces are declared from the SDK's headers
  by a script and committed.
- The default output followed through the system's own device notifications; a lost output
  opened again at once where it can be, a named one that went away replaced by the default.
- The local mute on Windows, performed only where the output mutes itself.

### Changed
- The capture is a platform module under the names it had; the Linux loop moved unchanged.
- A failure code the system writes as a result value reads in hex in the log.
- `lowlatd` refuses `--audio-server` on Windows with a line.

### Measured
- On the development machine, through the library's capture with nothing playing: 150 frames
  in three seconds of quiet, and none with the silent stream left out or with flagged packets
  skipped; a program playing zeros read back as exact silence, and every frame loud through the
  system's own sixteen-bit conversion; a tone at -30 dBFS back at 983 and 492, its two
  channels' levels; a program in exclusive mode ending the capture, which opened again after
  it.
- Live, as the system account in the console session, from an established client on a Windows
  laptop: a packet every 20 ms through twenty-second quiet spells, none dropped, and the beep
  after each heard whole; six switches of the default output while sound played, each followed
  within one or two packets; the speakers silenced while a guest was seated and put back as it
  left.

## 2026-10-15 - W2.4 reviewed: the loopback's clock, silence that stays silent, the mute per control

### Decided
- **The silent stream that keeps the loopback running is started once and never fed**
  ([impl-plan-windows.md](impl-plan-windows.md) W2, [05 §9.1](05-host.md)); the packets it
  then yields come flagged as silent and count as silence of their length, never skipped.
- **The host asks the loopback for floating point and rounds to sixteen bits itself**, so a
  program playing digital silence reads as silence ([05 §9.1](05-host.md)).
- The default followed through the system's device notifications, a named output that goes away
  replaced by the default, and a program in exclusive mode a lost device, taken again
  ([05 §9.3](05-host.md)).
- **The local mute only where the output mutes in hardware** ([05 §9.4](05-host.md)).
- Leaving one program out of the sound deferred to a step of its own, W2.6.

### Corrected
- [05 §9.5](05-host.md): no per-application exclusion holds on Linux only; Windows has the call.
- [05 §9.3](05-host.md): a sound device that never opened is asked for again every ten seconds,
  not never, since the sound server may arrive with a login after the first guest.

### Measured
- On the development machine, against a loopback of the speakers: a silent stream filled once
  and never fed kept it delivering a 10 ms packet every 10 ms for ten seconds, each flagged
  silent; stopped, 390 ms more and then nothing.
- A program playing zeros read back with 81 percent of the samples non-zero in floating point
  (at most 1.4e-9) and 23 percent one step off zero through the system's own sixteen-bit
  conversion; rounded by the host, exact zeros.
- A mix driven to about 1.6 of full scale read back at 0.9855: the system limits it before the
  loopback.
- With a quiet tone: the digital output's volume, applied by the system's engine, reached the
  loopback (-3.4 dB at 0.8, -24 at 0.2) and its mute, applied by the device, did not; neither
  the speakers' volume nor their mute, both the device's, did. The system's report named all
  four controls right.
- A program opening an output in exclusive mode succeeded past the host's two streams and ended
  both for good.

## 2026-10-15 - W2.3 built and checked live: input on Windows

### Added
- **A guest's keys, pointer and pads on Windows** ([impl-plan-windows.md](impl-plan-windows.md)
  W2.3, [05 §7](05-host.md)): the batch input call by scancode for the keys and one mouse for
  both pointers, and an Xbox 360 pad on the ViGEm bus for each pad, spoken to over the bus's own
  requests. The key table is generated from the system's own translation of a USB keyboard's
  keys and committed with its generator, as are the bus's declarations from its public header.
- The guest's thread follows the input desktop: attached with its devices and again when the
  input call refuses, the refused input going again at once.
- A pad is held until the bus says it is ready, then reported whole; a rumble an application
  raises returns as the guest's rumble message, from a request kept outstanding and polled by
  the guest's loop.

### Changed
- **The per-axis pad message's vertical axes are read pointing down** on both platforms
  ([01 §11.1](01-protocol.md)), and the client's per-axis call turns them over at the wire, so
  an application gives a stick the same way round to either call ([06](06-api.md)).
- Absolute motion converts to deltas on the host's `relative` bit, published by the display as
  it turns ([05 §7](05-host.md)); on Linux the display has no source for it yet.
- **An absolute position names the centre of its pixel** ([05 §7](05-host.md)), on both
  platforms: the input stack truncates the value back to a pixel, and a value at a pixel's near
  edge landed on the one before. The peer's far edge is the output's last pixel.
- On Windows a lock is corrected towards the host's own state, the peer's first message
  counting only for a lock it has on; **a lock key is the peer's lock state there, never a
  keystroke**, since a peer that reports the lock as a modifier sends the key down as the lock
  goes on and up as it goes off.
- A host refuses a pad's own report where it has nowhere to put one, and plays the pad from its
  whole states; the attention chord is refused on Windows until the service makes it.

### Measured
- Off the input desktop the batch input call inserts nothing and answers access denied; on it
  again, it inserts. The lock toggle reads true on a thread with no window.
- On the development machine, through the system's own pad interface: a whole state read back
  exactly, the bus ready 3 ms after the pad was plugged in, a rumble raised there back as the
  guest's rumble message, and the pad gone on its unplug and with its guest.
- Absolute positions through a guest's own devices, swept over both displays (the second at 125
  percent) and read back where the system put the pointer: every one a pixel up and to the left
  before the centre, and an output's first column on its neighbour's; every one exact after.
- Live, as the system account in the console session, from established clients on a MacBook
  and a Windows laptop: every key class landed as the scancode a keyboard on the machine gives;
  the buttons, both wheels in the peer's units, motion either way; a pad and its rumble, the bus
  ready 5 to 19 ms after plug-in; typing on the lock screen; the chord refused and logged. From
  the MacBook, Caps Lock toggled the host once every two presses until the lock key became the
  peer's state; an established host does the same.

## 2026-10-15 - W2.3 reviewed: the key table from the system's own, report pads, opcode 5's direction

### Decided
- **The Windows key table is generated from the system's own translation** of usage codes into
  scancodes ([impl-plan-windows.md](impl-plan-windows.md) W2), as Linux's is the kernel's. The
  codes peers send that no keyboard does land where an established host puts them, and the keys
  a scancode cannot carry -- Pause, Break, SysRq -- go as the system's keyboard driver reports
  them. The power key is not mapped, so a guest cannot sleep or shut down the host.
- On Windows the locks are kept in step from the host's own state, and a wheel's units go out
  as the peer counted them.
- **A pad sent as reports is played as the Xbox pad from its whole states** on a host with no
  device for the report, unless the application takes the reports ([05 §7.2](05-host.md)).
- **Opcode 5's vertical axes point down on the wire** ([01 §11.1](01-protocol.md)): the host
  reads them so on both platforms, and the client's per-axis call converts at the wire so its
  interface keeps the whole state's direction. Both at the build.
- The attention chord on Windows is the system's own call for it, never typed keys
  ([05 §7.3](05-host.md)), made by the service (W2.5), since the system takes it from a service
  alone; until then the host refuses it.

### Corrected
- [05 §7](05-host.md): absolute motion turns into deltas while an application holds the
  pointer (`relative`), not while the pointer is hidden.

### Measured
- The system's translation, called directly, maps 135 keyboard-page usages; an established
  host's table maps 128, adds the peers' extra codes, and leaves out the power key, F20 to F24
  and the language keys.

## 2026-10-15 - W2.2 followed up: the deadline takes its phase from the compositions

### Changed
- **On Windows the frame clock's deadline is the display's refresh** ([05 §2](05-host.md)):
  each picture carries when the system composed it, and the next deadline is the refresh
  nearest a grid that advances one interval per picture taken -- just before it, or just after
  it where refreshes between are skipped. A tick that found nothing new waits again at once
  instead of sleeping to the next deadline. The rate stays exact whatever its ratio to the
  refresh. Linux keeps the clock's own phase until the vblank event's time is read
  ([impl-plan.md](impl-plan.md) Phase 10).
- **A picture in flight is polled for while the loop waits for the display**, a millisecond at
  a time, on both platforms. That wait's timeout followed the device poke's schedule and held a
  finished picture uncollected for up to a refresh, which the waiting above made common: a peer
  was shown an encode of 9-10 ms on a still desktop.

### Measured
- Live, as the system account, to an established client, HEVC, the desktop of a second display
  at 1920x1080 and 120 a second with a window presenting numbered frames on it: composition to
  handed over p95 / p99 6.5-8.1 / 7.8-8.9 ms before, 0.11-0.45 / 0.19-0.60 after, across
  sporadic updates and 60, 90 and 120 Hz content, with no packet asked for again. The encode a
  peer is shown on a still desktop 3.8-4.7 ms before, 4.0-6.1 after (the poll's millisecond, on
  the refining pictures only); with content moving 1.1-1.6. Processor time on a still desktop
  with a guest seated 0.05-0.16 % of a core before and 0.16-0.21 % after, within what the
  system's accounting resolves.
- The pacing alone, replayed against the duplication with the same numbered frames, from a
  frame's present to the first capture showing it, p95, the compositor's own ~8.7 ms included:
  at 120 a second 24.4 -> 17.4 ms for 60 Hz content, 13.1 -> 6.9-7.7 for 90 Hz and 14.8-15.3 ->
  9.9-10.6 for sporadic updates; at 60 a second 22.2-25.4 -> 18.0 for 120 Hz content; at 90 a
  second 18.9-19.7 -> 17.8-17.9. The rate held exactly at all three.

## 2026-10-14 - W2.2 checked further: a lost device, a game's fullscreen

### Changed
- **An encoder that fails because its device went away is a rebuild** ([05 §2](05-host.md)),
  on both platforms: where the collects fail in a row and the display says its device is gone,
  the stream is built again on the device as it is now, and the guests keep what they asked
  for. Read as a refusal before, the failure would have dropped their preferences one by one.
- **On Windows an output asked for by name follows its monitor** when the system renumbers its
  outputs, which a driver restart does to every one: the monitor's own device path, learned
  when the output was captured, finds it again under its new name, said once in the log.

### Measured
- A restart of the GPU's driver under a stream to an established client over the internet:
  the device's loss seen within a frame, the stream rebuilt on the device as it came back, the
  monitor followed from `DISPLAY27` to `DISPLAY32`, the guest kept -- about four seconds, most
  of it the restart. Before the fix the stream waited for the old name and ended the guest.
- A program taking the display in exclusive fullscreen at 1280x720 and 100 a second, in the
  legacy and in the flip model: the stream rebuilt at its size and rate on the way in and at
  the desktop's on the way out, every frame of it carried.

## 2026-10-14 - W2.2: the desktop duplicated and converted on its own device

### Changed
- **The Windows host captures its desktop** ([impl-plan-windows.md](impl-plan-windows.md)
  W2.2): desktop duplication of the output asked for, or the primary, on its own adapter; the
  device, the encoder and the conversion on that adapter; the encoder's four inputs written by
  the conversion and registered once; the frame let go as soon as its conversion is queued. An
  output another adapter scans out is refused rather than copied across. Outputs are listed
  and named `DISPLAY1`, at their physical sizes and places on the desktop, with their turn.
- **The conversion runs on D3D11** in every layout the encoder takes there: NV12 and P010, and
  at full chroma the packed AYUV and Y410 words ([05 §3](05-host.md)). One compute shader per
  layout, compiled offline and committed as generated code, carrying the same rules as the
  Linux conversion and checked against the same reference. **Ten-bit full chroma is granted**
  on this platform, its round trip having agreed.
- **The present on Windows is the duplication's wait** ([05 §2](05-host.md)): a new image, or a
  refresh past the deadline with nothing composed, which is the same picture presented again; a
  frame of the pointer alone ends no wait.
- **The pointer is reported by the display itself on Windows** ([05 §8](05-host.md)): position,
  hotspot, picture and the three bits as the system gives them, one message once the state has
  held. The shared pointer type carries the reported state and the relative and suppressed bits
  reach the wire; Linux keeps its own rule.
- **A switch of desktop is followed**: a duplication lost to the lock screen, an elevation
  prompt or a mode change is made again on the input desktop, the encoder kept, and a desktop
  out of reach holds the last picture; each is said once in the log, with the desktop it landed
  on. The display is kept awake while a capture exists.
- `lowlatd` declares per-monitor awareness in its manifest, embedded by its build script.
- The client's plane split and the host's conversion share the device's compute helpers.

### Measured
- The conversion lands on the colour reference sample for sample in all four layouts on the
  development card; a desktop-like picture converted, encoded and decoded comes back at 57 dB
  of chroma or better in each, full-chroma detail at 52-54 dB where a subsampled stream would
  give 12.
- On the real desktop at 2560x1440 and 120 a second: the first present in 6 ms, every wait past
  the deadline within 10.3 ms, a composition handed over in 0.05 ms at the median and its
  conversion queued by 0.26 ms.
- Live, as the system account, to an established client on a remote Windows machine over the
  internet: the desktop through the lock screen, the secure attention screen, a switch of
  display and both codecs, the encode about 3 ms at the median and no packet asked for again.
  Composition to the conversion queued 0.35-1.5 / 4.6-7.2 / 7.5-8.6 ms at p50 / p95 / p99, the
  conversion 0.07 ms on the device: the tail is the frame clock's deadline, which a composition
  landing before it waits for.

## 2026-10-14 - W2.2 reviewed: the pointer's bits, DPI awareness, a still desktop

### Decided
- On Windows each of the pointer's bits comes from its own source
  ([impl-plan-windows.md](impl-plan-windows.md) W2): `hidden` from the duplication's own
  visibility of the pointer, `relative` from the system's show state or a pointer whose picture
  is one value throughout, `suppressed` from the show state's touch flag; the position is where
  the pointer points; one message once the whole state has held for more than 18 ms.
- The host is per-monitor DPI aware: `lowlatd` declares it in its manifest and the library
  sets its own capture and input threads to it.
- The duplication's frame that carries only the pointer, and a wait past the frame's deadline,
  are presents of an unchanged picture; whether the image changed is the duplication's report.
  The display is kept awake while a capture exists. The conversion writes the encoder's own
  inputs through unordered-access views, and full chroma is the packed layout.
- The development machine's second display moved onto the NVIDIA card, so the gate's switch
  between displays stays on the encoder's GPU.

### Corrected
- [05 §8.1-8.3](05-host.md): `hidden` on the wire is the overlay state -- the pointer drawn
  into the picture, or not drawn -- and `relative` is the intent; a far side goes relative on
  either. The table had them folded the other way, and the state machine echoed one into the
  other.
- [05 §3](05-host.md): the encoder's own conversion is not dearer on the vendor's 2025 hardware;
  the rule stands for the colour description, the layouts and one conversion for every encoder.
- [05 §7](05-host.md): on Windows the aware mode is a code requirement too, since the
  duplication call refuses an unaware thread.

### Measured
- An unaware thread's duplication call is refused (`DXGI_ERROR_UNSUPPORTED`); the per-monitor
  mode on the thread alone is enough, and the coordinates the system hands back are scaled
  without it.
- The first acquire on a still desktop hands over the current picture at once, identical to
  the screen; a moving pointer over a still desktop arrives as frames of its own every ~2 ms.
- The encoder registers NV12 and P010 textures bound only for unordered access, takes one
  input submitted again while its first picture is in flight, and encodes AYUV and Y410 at
  full chroma; textures three pictures tall are refused as planar input.
- At 2560x1440 and 120 a second the encoder's own conversion against a compute conversion into
  NV12: 3.1 against 3.2 ms p50 for H.264, 6.2-6.5 against 5.8-6.0 for HEVC, whose p99 reaches
  the frame interval (~8.5 ms) at the card's low power state.

## 2026-10-14 - W2.1: the vendor encoder on D3D11

### Changed
- **The vendor encoder runs on Windows**, bound to a D3D11 device
  ([impl-plan-windows.md](impl-plan-windows.md) W2.1): the encoder is one on both platforms and
  what it is bound to is a platform module. On Windows it runs asynchronously and sets an event
  of its own as each picture finishes, so a collect asks the event and the lock behind it waits
  for nothing. The stream builds it on a device of its own and runs the synthetic source; a
  display is refused as nothing to capture until W2.2, and full chroma by the census.
- **The quality setting reaches the vendor encoder whole** ([05 §4.1](05-host.md)), on both
  platforms: the fastest preset in one pass for lowest latency and balanced, the most thorough
  with a second pass for highest. Every setting used to run the middle preset with a second
  pass -- which only the highest asks for -- and only the quantiser floor followed the setting.
- **The frame loop sleeps on the encoder's completion where it reports one**, so a picture is
  collected as it finishes rather than on the poll after; elsewhere it polls as before.
- **`lowlatd` raises its process class to high on Windows**, once at startup, and holds the
  system timer at a millisecond as the library's handles do ([02 §1](02-io-shell.md)).

### Measured
- The library's D3D11 decoder takes the encoder's pictures of the synthetic source back at 73 dB
  or better, in H.264, HEVC and ten-bit HEVC, and exactly with the second pass; broken on
  purpose, a neighbour's picture scored 21 dB and a lost chroma plane 6.
- A ready collect takes 18 to 24 us; one not ready is answered in under 5 us.
- Two established clients, macOS and Android, streamed the synthetic picture over the LAN in
  both codecs and switched between them with both seated, with no loss.
- The encode at 1080p60, live: 7.8 ms at the median before the three changes above, 1.3 to 3.0
  after, p99 6 to 10. **A test of a few seconds sees neither tail**: within ten seconds of a load
  this light the card lowers its clocks, and only a minute's run shows the stream's figure.

## 2026-10-14 - W2.0: the host builds for Windows

### Changed
- **The host's crates and the library's host half build for Windows**
  ([impl-plan-windows.md](impl-plan-windows.md) W2.0), each platform module in its place and
  refusing until its step rather than pretending: the display lists no outputs and finds
  nothing lit, a stream finds no encoder, and a guest is admitted with its input off. The
  library there carries the halves the build asks for, as on Linux ([06 §3b](06-api.md));
  hosting starts, and a guest that joins is ended for want of an encoder, which the
  application sees as `fatal`.
- **The daemon's side of the desktop session is a platform module**
  ([07 §10](07-platforms.md)): the session helper and the tray, which only Linux has, sit
  apart from the service, so the service builds everywhere; on Windows the two roles refuse
  with a line.
- The pointer's shared type and the turning of a rectangle upright move to the capture crate's
  root, and what a guest's devices hand back to the stream to the injection crate's, all of it
  built everywhere.
- Two port tests take their ports below both systems' ephemeral ranges. Windows hands out
  ephemeral ports nearly in order, and a port one test had just let go of was taken by another
  running beside it.

### Measured
- On Windows the lints pass and the tests go from 977 to 1214, none failing: the host's own
  among them, on the synthetic source and a fake encoder, and the library's gates with both
  halves inside it. On Linux the list of tests is the one it was, and each gives the result it
  gave.

## 2026-10-14 - W2 planned: the Windows host

### Decided
- The whole host is one process of the system account in the active console session, which
  lowlatd's service starts there and starts again when the console's session changes; it
  follows the input desktop onto the lock screen and elevation prompts itself
  ([impl-plan-windows.md](impl-plan-windows.md) W2). This replaces the split
  [07 §10](07-platforms.md) implied; an application embedding the host half runs it the same
  way.
- NVENC alone, on the capture's D3D11 device; AMD's and Intel's encoders deferred to a display
  that renders on their GPU; no Vulkan or system encoder on Windows.
- Desktop duplication converted straight from the acquired image into the encoder's input, the
  frame released once the conversion is queued: two passes after composition. Eight-bit BGRA
  asked; the pointer as reported; rotation declared; the device on the output's adapter.
  Outputs are named `DISPLAYn`, the desktop's corner taken when none is asked for.
- Input by scancode through the platform's own usage translation, the shared expander
  unchanged; pads as ViGEm Xbox 360 devices, no bus meaning no pads.
- Sound through the loopback of the default endpoint, kept running by a silent render stream,
  since a loopback delivers nothing while nothing plays (measured); [05 §9.1](05-host.md)
  amended.
- The service only starts and watches the host; configuration in a file only the system
  account and administrators read; install and uninstall from an elevated shell. The floor is
  Windows 10 1703. The gate: established clients on macOS and Android on the LAN, and the
  wide-area leg run with the host here and the clients remote.

## 2026-10-14 - W3 added: the host's own virtual display

### Decided
- A host with no monitor gets a display driver of its own, and the host converts the composed
  desktop straight from the system's buffer: one pass after composition where desktop
  duplication behind a virtual display costs two ([impl-plan-windows.md](impl-plan-windows.md)
  W3). The driver shares each buffer once, signals a fence after each acquire, and holds the
  buffer until the host's release fence passes, bounded well inside a frame period; it never
  waits for the host on the device. It converts nothing, so a change of format never re-signs
  it.
- No application supplies frames: W2's open question is answered by W3, and nothing crosses
  the library's boundary ([06 §13](06-api.md) stands). Desktop duplication stays W2's, for a
  physical monitor, and W3 is measured against it.
- W2's virtual pad is the ViGEm bus's, with the Xbox layout; a HID device of the host's own is
  deferred.
- [07 §7.1](07-platforms.md) and §10 amended to match: the host ships one driver, the display,
  and the system's buffer and its fences cross in the modern handle form.

## 2026-10-13 - Demo: pads and sound on SDL, the Sony pads as reports on Windows

### Changed
- **The demo's pads and sound are SDL 3's** ([examples/client](../examples/client)), on both
  platforms ([W1](impl-plan-windows.md), amended). SDL's gamepads give the sixteen-button
  states, sent while the window is in front with the stick dead zone the toolkit applied; a
  DualShock 4 or a DualSense sent as its own report (`LOWLAT_PAD_RAW`) is read through SDL's
  HID layer and never opened as a gamepad, so nothing but the host writes it -- which brings
  the report path to Windows -- and its feature reports now go again in every session, since
  the library keeps none from one to the next. Sound plays from one SDL stream with the same
  75/150 ms window; the microphone stays the tone.
- **The toolkit leaves controllers alone** when the application asks
  (`MTY_APP_FLAG_NO_CONTROLLERS`, [PROVENANCE](../third_party/matoya/PROVENANCE.md)): on
  Windows it otherwise reads every pad and writes a lightbar of its own on a PlayStation pad's
  first report.
- **Where SDL comes from**: vcpkg on Windows, static, at the version `vcpkg.json` names; on
  Linux the system's through `pkg-config`, or where the system has none the static build
  `scripts/build-sdl3.sh` makes of the same release, which CI and the build workflow use, so
  the packaged demo still needs nothing beside the library.

### Checked
- The four Windows presets build at `/W4 /WX`; `client.exe` is 5.11 MB against 2.65, SDL the
  difference. The Linux build in a clean clone, against the system's SDL and the static one:
  the static demo needs exactly the libraries it needed before, and the packaging check that
  it needs no shared SDL fails on the other.
- On Windows against an established host, both pads on USB, a person at the pads. In the
  host's DualSense mode the DualSense whole, both ways -- sixteen buttons, touchpad, motion,
  rumble, the lights -- with all 295 of the host's output reports put on the pad; in its
  DualShock mode the DualShock 4 but for motion, which that mode never reads, its 350 rumble
  messages each written as a motor-only report; in its default mode both pads as the
  sixteen-button pad, with rumble. Each pad read raw sent 251 reports a second, none refused,
  and was never opened as a gamepad. Through Windows' HID stack every report comes at its own
  length, and a 100 ms stall in the loop loses none. Sound with the single resync after the
  host's silence that every build before logged too. In WSLg, sound through SDL's PulseAudio
  path and the tone, with the static SDL as well.

## 2026-10-13 - Demo: CMake on Windows, the library linked in

### Changed
- **The demo's Windows build is CMake** ([examples/client](../examples/client)), with the
  presets an application that links the library into itself uses: clang-cl's, which find
  Visual Studio and the Windows SDK themselves and need no developer environment, and Visual
  Studio's compiler's, from its x64 one, each in release and debug
  ([W1](impl-plan-windows.md), amended). The nmake makefile is gone; the GNU makefile stays
  for Linux, CI and packaging, and the toolkit is still built once by its own makefile.
- **The library is linked in** from its static build, asked of cargo on every build, which
  answers at once when no crate changed: `client.exe` is the one file, 2.65 MB against 3.17 MB
  for the program and the library's DLL. A release build optimises the demo's own code across
  its files at the link, whole with Visual Studio's compiler and thin with clang-cl; the
  library comes optimised whole already.

### Checked
- All four presets build at `/W4 /WX`, clang-cl's in a process with no developer environment;
  the release builds carry the link-time flags, no build imports the library's DLL, and each
  starts with nothing beside it. Every string the demo prints is in both release builds.
- Against an established host, both release builds, two sessions of a minute each with the
  preferences, the decoders and the kind walked, the microphone's tone and the translation's
  probe: every timed event at the same second as the build before, sound and microphone alike,
  none dropped. Decode 2.11 and 2.04 ms against 2.14, arrival to present 6.8 and 7.1 ms against
  7.5: within one run's spread of the next, so no gain or loss is claimed for the link-time
  optimisation.

## 2026-10-13 - Demo: C++20, a file per part

### Changed
- **The client demo is C++20** ([examples/client](../examples/client)), on the same toolkit
  and the same two makefiles: the atomics are the standard library's, the pointer's buffers
  vectors, the library's structs set up by their size, and every function the library or the
  toolkit calls back is noexcept, so nothing unwinds through either. The key table is
  generated as a constexpr table, C++ having no index designators. MSVC builds the demo with
  warnings as errors, the toolkit's header outside them; the GNU build links the C++ runtime
  in, so the packaged demo asks the machine for none.
- **A file per part, each holding its own state**: the app and its window, the knobs, the
  session, signaling, the presenting thread, what the window shows, keyboard and mouse, pads,
  sound, the line each second, the clocks and lines. The struct of a hundred fields that
  every function reached into is gone; each header says which thread calls what, and the line
  each second takes each part's figures through a call that returns and clears them. The
  knobs are read once at start, but for a relay's password, read at each attempt and kept
  nowhere.

### Fixed
- The flag saying a session's rate was asked for was written by two threads, the presenting
  one and the reconnect; it is atomic now.

### Checked
- MSVC at `/W4 /WX` and g++ 14 with the GNU build's warnings, clean. On Linux the demo links
  against the client-only library as CI links it, `make check` passes, and the binary needs
  none of the machine's C++ runtime. Every string the demo prints is in the new binary as in
  the C one, compared from the binaries. Against an established host, two sessions of a minute
  each with the preferences, the decoders and the kind walked, the microphone's tone and the
  translation's probe: the same events in the same order at the same seconds, and the decode,
  sound and microphone figures alike; on Linux too, under WSL, decoding on the GPU.

## 2026-10-12 - Client and host: each address offered once

### Fixed
- **An attempt offered its IPv6 address twice** ([03 §3](03-connectivity.md)), the client and
  the host alike. The host candidates were raised as the attempt began and the reflexive
  answers by the session's loop, which skipped only the answers it had raised itself. Nothing
  translates IPv6, so a reflexive server on that family reports the IPv6 host candidate
  itself, at the same port, and the loop raised it again, marked the same. Harmless on the
  wire, where a repeat is dropped, but a second message through signaling and a second event
  to an application that relays what it is given. The loop is now handed the host candidates
  and skips an answer that repeats one; an answer that differs from every one is raised as
  before, and what the answers say of the translation is still read from all of them.

### Checked
- A test on each side drives a real attempt against two reflexive servers on loopback,
  answered strictly in order: the first reports one of this machine's own addresses at the
  attempt's port, the second another address, whose arrival proves the first was in hand.
  Each failed on the old code with the address offered twice.
- Windows 977 tests; Linux, on a clean clone, every form clean and 1268 tests, the two
  dual-stack name tests failing under WSL as before. Live against a stock host with a
  dual-stack reflexive server: the client's IPv6 address offered once, before the readiness
  marker, where it had gone out twice in all six runs earlier that day, and the path
  established over IPv6.

## 2026-10-12 - Audio: the codec library replaced

### Decided
- **rusty-opus 1.0.1 replaces opus-rs**, for the host's sound and a guest's microphone on the
  host, and for the host's sound and the application's microphone on the client
  ([10 §6](10-client.md)). Measured in this system's own configurations beside the reference
  decoder: every stream tried decodes to within one step of a sample of the reference
  decoder's output, the hybrid packets a voice produces included -- which the old decoder
  read at a tenth to a half of their level, so a stock client's microphone reached this host
  quiet; two hundred thousand random packets were decoded or refused with no panic, where the
  old decoder panicked on one in six hundred; a stereo packet handed to a mono decoder is
  decoded as the reference decodes it rather than refused; neither half allocates per frame;
  and each costs about what the reference does. Its `unsafe` is SIMD kernels chosen at run
  time, each documented and tested against a scalar twin; BSD-3-Clause, no dependencies, no
  build script, and its research and profiling features, the only parts that read the
  environment or write a file, are off unless asked for.
- **opus-pure was measured beside it and not taken.** It is a fork of an earlier release of
  the same codebase and decodes identically, but its encoder allocates four or five times a
  frame, which a frame path here may not, and it needs a newer compiler than this workspace
  declares.
- **The microphone's mode is unchanged**, the transform alone; its reason is restated, since
  the decoder it was chosen around is gone: the least delay of the modes, and one every
  receiver decodes whole.

### Changed
- **The decoder's containment stays, as a guard rather than a repair**, and its test makes its
  panic to order inside the contained call, since the codec in use will not panic for it; the
  rebuilt codec is then shown decoding a real packet.

### Checked
- The audio crate's tests unchanged and passing on the new codec -- levels both ways, the
  transform mode's packets, the bitrate live, a frame encoded and a packet decoded without an
  allocation -- and the containment's test shown failing with the panic moved outside the
  contained call. The supply-chain gate passes: advisories, bans, licenses and sources.
- Windows 976 tests; Linux, on a clean clone, every form clean and 1266 tests, the two
  dual-stack name tests failing under WSL as before. Live against a stock host: the client's
  microphone, compressed by the new encoder, recorded at the host's virtual microphone for
  twenty seconds at exactly its level and pitch with no tenth silent; the host's stereo sound
  decoded at its full rate for the whole run, none refused and no panic contained.

## 2026-10-12 - Core: the path is the one the winning answer travelled

### Fixed
- **A session could claim a source of the other family toward its peer**
  ([03 §5](03-connectivity.md)). The path was the address our answered check had been sent to,
  paired with the address the answer arrived at. A peer that has already chosen its path
  answers every later check over that path, so an answer can come back from another address
  and from the other family: against a peer that had settled on IPv6 first, the answer to an
  IPv4 check arrived over IPv6, the session claimed an IPv6 source toward an IPv4 address, the
  system refused every datagram, and the peer, hearing nothing, ended the attempt. Whether it
  happened was a race over which family the peer settled on first. **The path is now the one
  the answer travelled**, the address it came from and the address it arrived at -- which is
  where the peer is, so both ends meet on one path. The client and the host alike: both punch
  with the same engine.

### Changed
- **The client logs the path it latched, both halves** -- `client: path established, to=...
  from=...` -- where only the destination was visible before.

### Checked
- A check to an IPv4 address answered from an IPv6 one establishes the IPv6 path with the IPv6
  address the answer arrived at; shown failing against the old rule. The existing connectivity
  tests pass unchanged, the namespace topologies included. Against a stock host with both
  families, six connects each latched the same IPv6 pair at both ends and streamed, and IPv4
  only still latches its IPv4 pair and streams; the race itself did not come up in those six.

## 2026-10-12 - C5.25: the client's microphone

### Decided
- **The client sends the application's microphone** ([10 §6](10-client.md),
  [06 §3b](06-api.md), minor 25): `lowlat_client_send_microphone(cl, samples, count)`,
  sixteen-bit mono at 48 kHz in whatever lengths the device delivers. The library cuts frames of
  ten milliseconds and carries the remainder to the next call, because a host takes whole frames
  and drops the rest; the frames cross a fixed ring to the session thread and the call never
  blocks.
- **Compressed unless uncompressed sound was declared**, as the stream's own declaration decides,
  and compressed **in the codec's transform mode alone**: the hybrid packets its speech mode
  produces for a voice came out of this library's own decoder at a tenth to a half of their
  level, where the transform's come out whole through it and through the reference decoder
  alike. That decoder is also what this host reads a peer's microphone with, so the codec
  library is replaced next.
- **opus-rs 0.1.32 is taken**: 0.1.31 encoded the transform mode at ten milliseconds of mono at
  about a fifth of its level, through the reference decoder too.
- **The host's answer is the library's to read** and is raised as `LOWLAT_EVENT_MICROPHONE`, on a
  change only: every session starts with the microphone taken, a `"0"` stops it, and while it is
  stopped the call is refused with `LOWLAT_ERR_MICROPHONE_OFF` and the partial frame forgotten,
  so a device left open costs nothing on the wire.
- **The demo sends a tone as its microphone** with `LOWLAT_MIC_TONE`, since its toolkit captures
  no sound.

### Fixed
- **What a host's microphone answer means was written backwards** ([01 §11.4b](01-protocol.md),
  [05 §9.6](05-host.md), [06 §3](06-api.md)): it only ever turns a peer's microphone off, and a
  peer told nothing sends. This host's announcements were already right; their stated reason is
  corrected.

### Checked
- The frames' cut, the transform-mode encoder at level through its own decoder, an uncompressed
  microphone reaching a host sample for sample, a compressed one at its level in every tenth of a
  second after the first, the host's answer gating the microphone with one event a change and
  none handed over as an application message, and the boundary's refusal. Each shown failing
  with what it guards broken: the remainder dropped, the samples written big endian, the speech
  mode, a `"0"` ignored, an event on every answer, the answer handed over, the refusal skipped.
  The speech mode first passed the level check, which had been reading only the settled last
  tenth; it reads every tenth now.
- The demo builds clean under the strictest warnings with the tone in it.
- Windows: clippy clean and 975 tests. Linux, on a clean clone: the same forms clean and 1263
  tests pass, the two dual-stack name tests failing under WSL as before, and the demo compiles
  clean there too.
- **Live against stock hosts** (added later the same day). The demo's tone, recorded at a stock
  host's virtual microphone every tenth of a second for twenty seconds: uncompressed at exactly
  its level, peak for peak; compressed within three hundredths of a decibel; the pitch right and
  no tenth silent in either. That host switching its microphone off and back on under the
  connected demo reached the application as two events, under half a second and just over one
  second after the switches, with every call between them refused and nothing sent. A second
  host heard both encodings at a steady level by its owner's meter.

## 2026-10-12 - C5.24: the application's own control message

### Decided
- **An application may put a header of its own on the control channel** ([10 §8](10-client.md),
  [06 §3b](06-api.md), minor 24): `lowlat_client_send_control(cl, opcode, a0, a1, a2)`, for a
  host that understands more than the protocol does on an opcode the protocol already has. One
  call for any such message rather than one per message: what a host makes of it is between
  the host and the application, and a host that does not know it reads the opcode's own
  meaning.
- **Sent exactly as given, header only.** The three arguments are written big endian as every
  header's are -- a host that reads them the other way round has them swapped by the caller --
  and the library reads none of it, so a message on an opcode it also speaks changes nothing it
  keeps: one on the pad unplug's opcode forgets no pad. No body: a body's length and framing
  are each opcode's own.
- **In order with the input.** It crosses the input's ring rather than the queue user data
  takes, so it keeps its place among the keys around it; it never blocks, and a full ring
  drops and counts it as it does input.
- **Refused, session or not**, for the opcodes the library sends for the session itself (10,
  11, 13, 21, 35), which sent behind its back leave the host and the library disagreeing about
  the session, and for those whose message has a body (17, 23, 31, 32).

### Checked
- The header's thirteen bytes for a message whose caller swapped its arguments; a pad's
  deduplicated state and its family surviving a message on the unplug's opcode, where a real
  unplug frees both; every refused opcode before and during an attempt; and the message
  reaching a host between two keys with its arguments intact. Each shown failing with what it
  guards broken: the arguments swapped, the message dropped, the pad forgotten by the mapping
  and by the attempt, the refusal opened, and the refusal made to wait for an attempt.
- Windows: clippy clean and 969 tests. Linux, on a clean clone: the same forms clean and 1257
  tests pass, the two dual-stack name tests failing under WSL as before.

## 2026-10-09 - W1.11: the static library

### Decided
- **The client library also builds as a static library for an MSVC link**
  ([06 §3b](06-api.md)): `cargo rustc -p lowlat-sdk --release --crate-type staticlib` gives
  `lowlat.lib`, for an application that links the client into its own image. It is asked for
  by name rather than listed among the crate's kinds, so no other build spends a second
  whole-program link on it.
- **It names its system libraries inside itself**, as linker directives, so the link takes
  `lowlat.lib` alone. The C runtime is the application's to choose: the static release one
  links as it is, the static debug one with `/NODEFAULTLIB:libcmt.lib`.
- **Release only.** Optimized whole, it is one object holding the entry points and the
  directives together; a debug build is half a gigabyte of separate objects, and the one with
  the directives is never taken.

### Checked
- An ABI gate links a C program against `lowlat.lib` and nothing else under both static
  runtimes, the linker's warnings as errors, and has the client's deliberate panic contained;
  shown failing with a system library left out of the directives, and with the debug
  runtime's set-aside removed.

## 2026-10-09 - C5.23: the codec from the parameter sets

### Fixed
- **A host of the earlier generation never got a picture shown in HEVC.** Such a host writes
  the first codec's number in the video header whatever it codes, and the client classified
  each unit by that byte, so an HEVC stream never showed it a parameter set to build from:
  the picture froze at the last H.264 one while sound and input carried on
  ([01 §11.3](01-protocol.md)). The client now takes the codec from the parameter set that
  builds its decoder, as [10 §5](10-client.md) already said: a sequence set is H.264, a video
  set on the base layer HEVC. `0x41`, which reads as both a video set on another layer and an
  H.264 predicted slice, is never taken as a set. Status reports the codec the decoder was
  built for.

### Checked
- The feed's test, an HEVC video set under a header naming the first codec, shown failing
  before the fix; loosening the video set back to any layer fails nine tests.
- Live: the codec, chroma and depth walk against a host of the earlier generation, every
  state shown and the host's stream as asked in each (8 and 10 bits, 4:2:0 and 4:4:4), and
  against a current host, which degrades what its encoder cannot give and was followed.

## 2026-10-06 - 15.7: the translation in front of the client's port

### Decided
- **The client says what translation sits in front of its port** ([03 §6.1](03-connectivity.md),
  [06 §3b](06-api.md), minor 23): the number game consoles give it -- 1 nothing translates,
  2 one public port for every destination, 3 a port per destination or no answer -- beside
  how the translation maps, where the first server saw the port, and the gateway's view.
- **The mapping alone decides the number, from two server addresses.** One answer says where
  the translator put the port for one destination; a second says whether that place is the
  same for everyone, and two ports of one address split the dependent kinds further. Plain
  reflexive servers, the ones an attempt asks, suffice; filtering is not measured.
- **A confirmed mapping on the gateway numbers 2**, the raw mapping reported beside it: behind
  a translator that moves source ports the mapped port is still reached at the address a peer
  is told. The gateway's view -- confirmed, a second translation beyond it, a carrier's range --
  is read as it stands when the result is read.
- **On the port every attempt binds**, on a thread of its own: the handle's held socket, lent
  and given back as it was, or the stable port bound for the probe. An attempt begun during a
  probe stops it, what was known before standing; an attempt's own answers fill the result
  once two server addresses answered. IPv4 only.
- **The demo prints it** before its attempt with `LOWLAT_NAT=1`.

### Checked
- Every check shown failing with what it guards reverted: 27 on Windows -- the classifier,
  the probe, the client's thread and the attempt's fill, the boundary and the C harness against
  the built library -- and on Linux the receive's own and the namespace judge's.
- Windows: clippy clean and 962 tests. Linux, on a clean clone: the same forms clean and 1251
  tests pass, the two dual-stack name tests failing under WSL as before; a first run found
  exact float comparisons in a new test that the newer toolchain here does not flag,
  rewritten before the commit.
- The namespace matrix with a second reflexive address: 18 of 18, every topology numbered as
  it must be -- the cones, the carrier-grade pair and the hairpin 2, the symmetric translator
  3, the multihomed host with nothing in front of it 1, and the mapping daemon's gateway 2
  with the mapping confirmed and 3 without -- and the punch's outcomes unchanged.
- Live on the development network and the second, each beside an independent tool run on the
  same machine: both translators keep one port for every destination, 2 by both, plain and
  with the port mapped, the mapping confirmed. The demo printed the same and connected.

## 2026-10-06 - 15.6: the review's fixes

### Decided
- **The port a handle keeps mapped is the handle's from creation** ([03 §6](03-connectivity.md),
  [06 §3b](06-api.md)): bound there, held between attempts, lent to each, and bound again by
  the attempt's own thread the moment it ends. A second handle with the same seed mapped the
  first one's port at creation and deleted it on its walk; it now walks past it before
  anything is mapped. The system firewall's question comes at creation when the mapping is
  kept.
- **Nothing asked is forgotten.** A request cut short by destroy or a move may have been carried
  out, so it is deleted with the rest; a request is never sent once a stop is seen. Destroy and
  a move cut every wait, the connect included -- a connect waited for in slices -- and the
  delete's quarter second is counted from destroy.
- **A renewal nothing answers is tried until the mapping lapses**, PCP's and NAT-PMP's at half
  the time left and never under four seconds apart, UPnP's every thirty seconds, the mapping
  and its nonce kept meanwhile: giving up at the first silence lost the nonce, and a gateway
  that still held the mapping then refused a new one for the same port for up to two hours.
- **An attempt looks again**: the ladder climbed at once when nothing is mapped, a mapping
  checked against the gateway and the address toward it and renewed. A look cuts nothing
  short and comes at most once in ten seconds.
- **The gateway's entry names the machine as well as the seed**: `ll-`, the seed's hash, and a
  keyed hash of the machine's own identifier, so nothing of the identifier leaves the machine.
  Two machines sharing a name or a seed deleted each other's entry every five minutes. An
  entry is read before it is deleted, so one that lapsed and was taken since is left alone.
- **UPnP climbs further**: a connection service that says it is down is passed over, as is one
  that answers with no protocol at all; the search goes out twice in its wait; only the
  headers read must be text, and a description or a control answer is read whatever bytes its
  names carry.
- **The mapped candidate goes out unmarked**, the address no reflexive server reported of the
  socket.
- **Smaller**: a range ending at the last port (a debug build's arithmetic stopped the mapper);
  renewals that state the port and address granted and suggest the port, and never state an
  address that cannot be one; a route metric printed negative; a gateway of 0.0.0.0 passed
  over; a datagram past the longest message passed over; a refusal logged once per protocol;
  the response reader's head read from its cap, so its outcome is the same at every cut, and
  the fuzzing rule that came of it ([08 §6](08-testing.md)); the example client's line for an
  address that moves or a first refusal.

### Checked
- Every fix's check shown failing with the fix reverted, 22 in the mapping crate and 5 in the
  client; one was vacuous at first -- the connect's check skipped a start that had blocked
  before timing it -- and was rewritten.
- Windows: clippy clean and 942 tests. Linux, on a clean clone: the same forms clean and 1231
  tests pass, the two dual-stack name tests failing under WSL as before.
- The eight mapping targets fuzzed two minutes each with no crash, from 0.8 million runs of
  the response reader to 134 million of NAT-PMP's. The reader never reached its head cap,
  then or in five minutes allowed 16 KB, so it is now seeded at its caps
  ([08 §6](08-testing.md)): with the head's fault put back, the fuzzer found it in 11,763
  runs; with the fix, two million runs in five minutes found nothing.
- Live on the development network, each protocol in turn: mapped, moved, made again after the
  gateway lost it, and deleted at destroy within 32 ms. The first run showed a port moved to
  mapped only at the next retry, four seconds on in the test and five minutes in a client --
  the next look was timed from the last whatever its port, which the fake gateway's short
  retry hid; it is mapped at once now, 3 to 4 ms after the delete.
- Live on the second network through a pause of the test's own traffic to the gateway: the
  renewal went unanswered, the mapping was kept, and it was renewed after the pause.
- Two copies of the example client on one machine and one seed: the second walked past the
  first's port at creation, each held its own entry, the first's outlived the second, and
  nothing was left after both; each confirmed its mapping and connected to the host.

## 2026-10-05 - 15.5: the mapping documented, and Phase 15's gate

### Decided
- **[03 §6](03-connectivity.md) describes the mapping as built**: the anchor it is, the ladder,
  the leases and their checks, another device's entry never touched, the mapped address offered
  only once a reflexive server confirms it, and the firewall's question on Windows. The
  deferral it replaced is kept as a dated note. [02 §1](02-io-shell.md) gains the mapper's
  thread.
- **The confirmation rule is the mapping crate's** and both the client and the fixtures' endpoint
  apply it, so what the namespace matrix proves is the rule the client runs.
- **A mapped pair in the namespace fixtures** ([08 §5](08-testing.md)): the symmetric topology
  with a real mapping daemon in one gateway and, beside it, the same gateways with no mapping
  asked for. A fixture endpoint publishes its candidates a line each, the gateway's mapping
  beside the reflexive address.

### Checked
- The mapped pair establishes: the endpoint behind the daemon maps its port by PCP, the
  reflexive server reports the gateway's address at the port the translator chose, and the far
  side's path is the mapped address. With no mapping asked for, both sides time out, as the
  symmetric pair does; the rest of the matrix is unchanged.
- The Linux bar on a clean clone; on Windows clippy and the changed crates' tests.

## 2026-10-05 - 15.3: the client's port and its mapping

### Decided
- **The port and the mapping are the handle's, named at creation** (minor 22,
  [06 §3b](06-api.md)); the attempt's configuration is untouched. Every attempt binds the port
  the creation info names or, when it names none, the seed's own -- 24000 plus a hash of the
  application's seed, or of the machine's name, modulo 2000 -- stepping up past one that is
  taken. `port_mapping` starts the mapper at creation, so the mapping is usually in before the
  first answer; it follows the attempt's port when the bind walks and is deleted at destroy.
- **The mapping is offered once a reflexive server confirms its address**
  ([impl-plan Phase 15](impl-plan.md)). The session thread reads the mapper's external address
  and port without a lock and offers them once, never an address and port already offered,
  which behind a gateway that keeps ports is the reflexive candidate itself.
- **The gateway lists the mapping under the seed**, so another machine on the same port is
  never taken for a leftover of ours and deleted.
- **A caller built before the port gets the stable port, with no mapping.** No release of the
  client half has been published, so none is held to its per-attempt port; the creation info is
  read as far as `size` reaches from this minor, as the other structures are.
- **On Windows a socket is bound for exclusive use** ([02 §5](02-io-shell.md)). A dual-stack bind
  there succeeds on a port another socket holds in one family, so a walk never saw such a port
  as taken and that family's datagrams went to the other socket (measured); Linux refuses such a
  bind already.
- **The stable port is what draws the Windows firewall's question**, and nothing is added to
  draw it. Measured from a fresh program path each time: a datagram socket bound to a port by
  number is asked about at once, one bound to a port the system picks never is, and a TCP
  listener is asked about either way. So a client with a stable port is asked at its first
  attempt, as an established client is, and allowing it admits what a peer sends the mapped
  port from a port this side never sent to.

### Checked
- Nine more tests: the stable port bound at every attempt, past a held one and back once free;
  the seed's port and description; the mapping confirmed in either notation and never for
  another address; the creation info read as far as its size, refused below minor 21's or with
  an unterminated seed; the status's mapping; a port held in one family walked past, on both
  systems.
- Fourteen behaviours broken one at a time, each turning its tests red.
- Live, the development network's gateway, each protocol forced in turn: mapped and listed in
  its table for this machine, moved with the port, made again at the next renewal after the
  gateway lost it -- PCP in 63 s, NAT-PMP in 34, UPnP at its next add -- and deleted in under
  10 ms.
- Live, the second network's gateway, which keeps the old lease on an identical add: the mapping
  made again at each renewal and listed near whole throughout, and during a session at its
  300 s renewal with the stream undisturbed.
- The example client from each network to an established host on the other, over IPv4: mapped
  by PCP on one gateway and UPnP on the other, confirmed by the reflexive server, the session
  established through both gateways, the mapping deleted at exit; with the mapping off, none.
  Both gateways keep ports, so there the mapped candidate is the reflexive one, and a path only
  the mapping gives is the namespace gate's to show.
- The Linux bar on a clean clone; on Windows the workspace's tests, nine more than before.

## 2026-10-05 - 15.2: the mapper

### Decided
- **A thread per mapper, asleep between renewals.** It maps when started and renews when due;
  a port that moves or a stop wakes it at once, and every wait on the network is cut into
  slices that look for either, so a stop never waits out an exchange. The connect of an HTTP
  exchange, which nothing can interrupt, is bounded on its own.
- **PCP is asked for the mapping itself.** A gateway that speaks only NAT-PMP answers a PCP
  request in its own version, which moves the ladder on at once, so an announcement first
  would add a round trip to every PCP gateway and tell nothing more. UPnP is reached only when
  neither answers ([impl-plan Phase 15](impl-plan.md)).
- **Only the gateway is asked anything.** Anything on the local network can answer a search,
  so the search goes to the gateway and to the group, out of the interface that faces the
  gateway, and only an answer placing the description on the gateway's own address is taken;
  a control service on any other address is passed over.
- **Another device's mapping is left in place.** Before an add, the entry on the port is read:
  one carrying this side's description is a leftover and is deleted first, and anything else
  is a conflict, reported with the protocol's code for one.
- **The default gateway per platform**: on Linux the kernel's routing table, its default route
  of lowest metric; on Windows the first gateway of the adapter holding the address that the
  default route leaves from.
- **A renewal is checked**, as planned: a UPnP lease is read back after the add, and a PCP or
  NAT-PMP gateway's epoch is held against this side's clock as the protocol specifies; a
  gateway that lost its state has the mappings made again by the same renewal.
- **A stop deletes within its bound**: PCP's and NAT-PMP's deletes in one exchange, sent again
  halfway through for those not yet answered, and UPnP's a port at a time. A refusal is logged
  when it changes, and finding nothing once, since a gateway that refuses refuses at every look.

### Checked
- 22 tests, 17 of them against a fake gateway on loopback that serves all three protocols and
  counts what it is asked: each protocol reached in turn, both ways a gateway says it takes
  only permanent mappings, a renewal that kept the old lease made again and one that grew left
  alone, a restarted gateway mapped again, a port that moves, a range mapped and deleted whole,
  nothing below 1024, nothing asked of another host, a leftover deleted and another device's
  entry kept, an external address that cannot be and one not stated, and a stop within its
  bound while an answer is slow and while nothing answers.
- Eleven behaviours broken one at a time, each now turning its tests red. Two at first did
  not: the old mapping of a port that moved, which the test let lapse rather than seeing it
  deleted, and the refusal to ask any host but the gateway, where no test had another host to
  ask.
- A fuzz target for the routing table's text: two minutes and 8.2 million runs with no crash,
  committed with two seeds. The seven parsers' targets ran again beside it, none crashing.
- The Linux bar on a clean clone; on Windows the workspace's tests, 22 more than before.

## 2026-10-05 - 15.1: the gateway's messages

### Decided
- **A crate of its own, `lowlat-portmap`**, its messages first: PCP, NAT-PMP, the search for a
  gateway and its answer, the HTTP subset, the URLs a gateway hands out, its description and
  its control actions ([impl-plan Phase 15](impl-plan.md), [00 D3](00-overview.md)). Bytes
  in, values out, no socket and no clock. Everything it reads comes from the local network and
  none of it is trusted: a length is checked before it is read, a size is capped before
  anything is held past it, and nothing that parses can panic.
- **Two parsing libraries and nothing more**: an HTTP response parser already in the
  workspace, for a response's head and its chunk sizes, and an XML reader in safe code, with
  document type declarations refused and its node count bounded.
- **A response is read again from its start at each read, within a bound**, so what is read
  depends on the bytes alone and never on where the reads were cut: a response that ends
  within the bound is whole whatever follows it, and one that has not ended by then never
  will be.
- **Plain HTTP to an IPv4 address and nothing else.** A name or a secure scheme is refused
  rather than resolved or followed, a redirect fails the exchange, and no byte that could end
  a request line reaches one.
- **A service's type is this side's own constant**, never the device's string, so nothing a
  description says reaches a header or an envelope.

### Checked
- 60 tests, among them replies captured from three gateways -- a router, a fibre gateway and
  a third in a test namespace -- with what identifies their networks replaced. Every captured
  HTTP reply reads whole at every cut.
- Twelve behaviours broken one at a time, each turning its tests red.
- Seven fuzz targets, one per parser, two minutes each with no crash: 1.2 million runs of the
  reader, which holds a response read whole and read in pieces to one outcome, and from 3 to
  140 million of the others. Each is committed with the seeds cut from the captured replies
  alone: minimized, the coverage the runs found came to some 5,000 inputs, and for parsers
  this small a coverage corpus is close to dead weight ([08 §6](08-testing.md)).
- The Linux bar on a clean clone; on Windows the workspace's tests, 60 more than before.

## 2026-10-05 - C5.22: an attempt confined to IPv4

### Decided
- **A client's attempt may be confined to IPv4**, `lowlat_client_config.ipv4_only` (minor
  21), in the byte that was reserved, so a caller built against an earlier minor gets both
  families as before ([03 §3](03-connectivity.md), [06 §3b](06-api.md)): no IPv6 host
  candidate, no IPv6 reflexive server, the host's IPv6 candidates declined with a log line, a
  relay taken only at an IPv4 address. It exists to exercise the IPv4 path's translation where
  IPv6 would connect directly. The example client sets it from `LOWLAT_IPV4_ONLY`.

### Changed
- **A renamed atomic call allowed**: the current stable toolchain deprecates the update the
  picture queue's release uses, and the warning failed the lint bar at every commit; it is
  allowed until the minimum toolchain has the new name.

### Checked
- The family rule's test, shown failing with the v4-mapped collapse taken out.
- Live against an established host, a minute with both families and three with IPv4 only,
  then a minute of each with the host's router no longer forwarding everything to it: every
  session established over IPv4 to the host's own port, which the host maps on its gateway
  itself. The host offered no IPv6 candidate in any of them. Once it did again, a minute and a
  half each: both families established over IPv6, and IPv4 only declined the host's IPv6
  candidate and established over IPv4, both clean.

## 2026-10-01 - W1.8: the system's decoder on Windows

### Decided
- **A decoder kind of its own**, `LOWLAT_DECODER_SYSTEM` (minor 20), and the table's last
  slot, `MF [Microsoft]`: the software kind stays the codec library's, whose device string is
  its directory ([06 §3b](06-api.md)).
- **HEVC at ten bits as well**, where W1 had planned eight bits alone: the system's HEVC
  extension decodes it in software bit for bit. H.264 stays at eight bits.
- **Last in the automatic order, after the codec library**: in one session with the decoders
  alternating it was 0.4 ms slower than the LGPL pair on H.264 and 1.1 ms faster on HEVC, and
  the pair also decodes full chroma ([10 §5.2](10-client.md)).

### Changed
- **The system's decoder on Windows**: the platform's media framework in software, loaded
  from the system's directory alone, started once and never shut down; H.264 on every edition
  that has it, HEVC where the extension is installed and licensed; planes. Every sequence
  parameter set is read first and a stream the decoder would hang on or write wrongly refused
  as fatal; every unit ends with an access unit delimiter, so each picture comes out of its
  own unit's call; one input and one output buffer, reused; rows copied by the decoder's own
  stride. Two worker threads for HEVC, half the processors for H.264.
- **A system library is opened from the system's directory alone** for this decoder, never
  from the application's, which a library's bare name searches first.

### Found
- **The H.264 decoder hangs inside its output call** on ten-bit, 4:2:2 and full-chroma
  streams, which its types accept; **the HEVC decoder decodes a ten-bit stream into an
  eight-bit output wrongly without an error**; and **the HEVC extension faults the process if
  it is told to start streaming before an output is set**. All three are kept from it.
- **The HEVC decoder ends a picture only at the next unit's start**: without a delimiter at the
  end of each unit every picture came out a unit late, and a picture of several slices not at
  all.
- **The H.264 decoder writes a picture cropped from the left or the top to the wrong place**,
  naming the crop's offset and not applying it.
- **The HEVC extension's licence is checked when it is made**: a package installed from a file
  rather than the store is refused there.

## 2026-09-30 - W1.7: Intel's decoder on Windows

### Decided
- **Intel's decoder comes second on an Intel GPU**: in one session per codec and kind, the
  decoders alternating, it measured within 0.1 ms of the system's interface there -- the same
  engine behind both -- so the system's interface stays first ([10 §5.2](10-client.md)).
- **Intel's older runtime hands out planes alone**, for the parts the current one does not
  reach. Checked on such a part (*2026-10-01*): a 2015 integrated GPU on its last driver, the
  runtime found through its own registry list, H.264 only (HEVC there needs a plugin, which is
  not loaded), every H.264 clip bit for bit, five minutes live as fast as the system's
  interface on the same GPU, and a restart of the GPU's driver survived.

### Changed
- **The vendor kind opens on an Intel GPU**: Intel's decoder through the runtime its display
  driver installs, found by the GPU itself and opened by its full path. The current runtime
  decodes on the library's own device, with the device's lock on, and hands out planes and the
  same shared textures as the open decoder, split behind the decode and signalled on the
  library's fence, nothing waiting for the decode; full chroma at both depths. Its slot is
  labelled `VPL [Intel]`, or `MFX [Intel]` for the older runtime ([06 §3b](06-api.md)). A
  device lost under it is found again on the same GPU and the session goes on.
- **The split runs under the device's lock**, since a vendor's runtime calls into the same
  context from a thread of its own.
- **On an Intel GPU the automatic order built Intel's decoder only to pass it over**
  (*2026-10-01*, found reviewing this step): it was probed first -- its runtime loaded, a
  decoder built per profile -- and then the system's interface, which measured no slower, was
  taken. The system's interface is now tried first there and Intel's decoder only where it does
  not open ([10 §5.2](10-client.md)). A test counting the probes failed first.
- **Five smaller faults from the same review** (*2026-10-01*): a device lost while a decoder
  is built on the older runtime takes the lost device's route rather than ending the session,
  and a picture whose stamp names no unit submitted goes to the unit its call submitted, each
  shown failing first; a unit's bytes left over once its picture is out end the unit, and a
  warning is retried at once, where both waited as a busy device does -- not reachable on the
  runtime here, which takes a whole unit, filler and a trailing delimiter included; a surface
  handed out without a sync point is given back; and the older runtime's surfaces are reached
  through raw pointers alone and copied by the layout they were made with, since the runtime's
  threads write them. The session's calls that take a caller's parameters are unsafe now, and
  a wait refuses another session's picture.

### Found
- **The runtime declines a unit without taking it** when fed faster than its own completion
  follows the device -- the eleventh to thirteenth unit of a small clip decoded back to back --
  and takes it a millisecond later; taken as "no picture", that picture was lost.
- **A device handed to the runtime without its lock is refused**, and the runtime then decodes
  on a device of its own; handed over with the lock, first of all, it is taken.

## 2026-09-30 - W1.6: AMF on Windows

### Decided
- **AMD's decoder comes first on an AMD GPU where its runtime has the low-latency mode**,
  having measured faster than the system's interface there in one session per codec and kind,
  the decoders alternating: a picture reached the application 4.0 to 5.6 ms sooner by handle
  and 3.8 to 5.4 ms sooner by planes, at the median ([10 §5.2](10-client.md)). Where the
  runtime lacks the mode, the system's interface stays first.

### Changed
- **The vendor kind opens on an AMD GPU**: AMD's decoder in its low-latency mode, driven by
  the library's own readers, which restore the order pictures leave in; planes and the same
  shared textures as the open decoder, split on the library's device behind the decode and
  signalled on its fence, nothing waiting for the decode. Its slot is labelled `AMF [AMD]`
  ([06 §3b](06-api.md)). A device lost under it is found again on the same GPU and the
  session goes on.
- **The example client's title names the decoder by its row's label**, `AMF [AMD]` or
  `D3D11 [NVIDIA]`, where it said only open or vendor, and follows a walk through the
  decoders.
- **A session nobody placed could leave the first GPU for another maker's decoder**
  (*2026-09-30*, found reviewing this step): with AMD's decoder in the vendor kind, the
  automatic order tried every maker's own decoder on every GPU before the system's interface
  on any, so NVIDIA's failing on the first GPU landed the session on AMD's integrated GPU.
  Both hardware decoders are now tried on a GPU, in that GPU's order, before the walk moves
  to the next ([10 §5.2](10-client.md)). A test with the first GPU's decoder failing failed
  first.
- **A picture decoded but not handed out was a lost picture and nothing more**
  (*2026-09-30*): a decoder whose split or read-back failed on every picture streamed nothing,
  with no keyframe asked and no session ended. A fault met taking a picture is now judged as
  one met decoding, on every decoder: a fatal one ends the session, any other tears the
  decoder down and asks for one keyframe ([10 §5](10-client.md)). A one-off read-back failure
  now costs a keyframe rather than a picture.
- **Four smaller faults from the same review** (*2026-09-30*), each shown failing first: the
  read-back now refuses a decoder texture of several slices, as the split already did, rather
  than reading its first; a picture handed out after its slot went to a later one is dropped
  rather than shown as that later picture; the decode thread's wait for the device asks the
  fence again after every wake, so a wake left over from an earlier timeout no longer lets a
  unit past the bound; and AMD's decoder, its buffer and its pictures can no longer outlive
  the runtime context they were made in -- a compile-time rule now, where it was the order of
  a struct's fields.

### Found
- **The processor time the handle kind took on the AMD GPU is the example client's**: by
  handle, drawing on a GPU other than the display's, its memory grows with every picture and
  its processor time with it, from about 3 % of a core to 30 in ten minutes, through either
  decoder there. The library's route alone does not grow. Left to W1.9
  ([impl-plan-windows.md](impl-plan-windows.md)).

## 2026-09-29 - W1.5: NVDEC on Windows

### Decided
- **NVDEC comes first on an NVIDIA GPU**, having measured faster than the system's interface
  there in one session per codec and kind, the decoders alternating: a picture reached the
  application 0.55 to 1.0 ms sooner by handle and 0.75 to 0.85 ms sooner by planes
  ([10 §5.2](10-client.md)).
- **A decoder that fails past recovery ends the session by the library's own departure**, then
  reports `LOWLAT_OUTCOME_DECODER_FAILED`: every decoder, on both platforms. A device lost
  under the vendor's decoder is such a failure, since its runtime does not come back in the
  process that lost it.
- **The vendor's decoder decodes into surfaces of its own where the driver can** (the 610
  series on, both platforms), and maps the decoder's own below it; it hands out planes and
  textures either way.

### Changed
- **The vendor kind opens on Windows**: NVDEC on an NVIDIA GPU, planes and the same shared
  textures as the open decoder, copied there by the vendor's runtime and signalled on the
  library's fence, the decode thread waiting for nothing. `lowlat_enum_decoders` lists
  seventeen slots there: the maker's own decoder at 8 to 15 on the adapters of 0 to 7, the
  software pair at 16 ([06 §3b](06-api.md)).
- **The vendor's decoder decodes into surfaces the backend owns**, on a driver of the 610
  series or later: each picture's decode queued on the backend's stream with its planes copied
  out behind it, so a picture read back to planes costs one wait and a picture of textures
  none. The surfaces are padded: at the coded size the driver refused some widths and decoded
  into short surfaces with the chroma misplaced, silently.
- **A picture of textures is timed on its device**: the decode figure status carries and the
  host is told is the device's own time from the take to the fence passing, one picture in
  eight, where it was the time the application's acquire saw the picture finished -- exact only
  when the acquire was waiting, so an application acquiring on its own cadence showed that
  cadence as decode ([10 §4.2](10-client.md)).

### Fixed
- **A decoder that failed for good left the session up**: the queue closed and the application
  was told, but the host went on streaming until the application disconnected. The library now
  leaves the session itself first ([06 §3b](06-api.md)); the test for it failed first.
- **The vendor decoder's copy to device memory wrote a picture's coded rows** into a slot laid
  out for its visible ones, past the planes into the allocation's slack; it copies the visible
  rows now.

## 2026-09-28 - W1.4: the handle on Windows

### Decided
- **The handle kind needs Windows 10 1703**, where the fence that says a picture is finished
  arrived; the library's own floor stays Windows 10. Whether a device has it is asked of the
  device, and below it the GPU's row stays for planes, the handle kind refused.
- **The example client's toolkit makes its device on the GPU the pictures name** in this step
  rather than W1.9, so handles are drawn live on every GPU and a move between them is proven
  end to end; W1.9 keeps the menu.
- **A lost device is found again by the library**, by its hardware, its identity having changed;
  no event, no new call.
- **The frame kind is a preference where the decoder changes**, and a request by name where it
  is asked for.
- **Linux's vendor decoder takes the same calls**, planes and its descriptor, and between its
  devices.
- **A move between GPUs waits for nothing** (amending the plan's drain at a change): each
  backing is a generation, and a picture of one the session has left is never handed out.

### Changed
- **Pictures leave the Windows system decoder as one shared texture per plane** (minor 19),
  split out of the decoded surface by one compute pass, read from the surface array itself
  where the device lets a shader read it -- every GPU here -- and through a whole-slice copy
  where not; shaders compiled ahead of time and carried as bytecode. `lowlat_frame` gains the
  planes' handles and the GPU they are on.
- **A picture is handed out once its device's fence has passed it**: published when queued,
  gated in the queue, the acquire sleeping on the fence's event, the decode thread waiting for
  nothing ([10 §4.2](10-client.md)).
- **`lowlat_client_set_frame_kind`** switches planes and handles at the next picture with no
  keyframe; **`lowlat_client_set_decoder` is accepted in a handle session**, a decoder that
  hands out none then handing out planes; each slot carries its own backing.
- **Eight-bit full chroma read back to planes is unpacked on the device** by the same pass: a
  millisecond a picture less at 2560x1440 ([10 §5.2](10-client.md)).
- **The example client draws handles on Windows**, its toolkit's device made on the pictures'
  GPU and made again when they move; Ctrl+Shift+H and `LOWLAT_KIND_EVERY` switch the kind.

### Fixed
- **The picture queue could hand out an older picture after a newer one**: a slot stolen and
  published again between the consumer's scan and its take was handed out under its older
  number. The number is read once the slot is held; found by a new model check, which failed
  first.
- **The queue's producer could drop a picture with a slot free** on a processor that orders
  memory weakly: its last-resort count of held slots used plain loads. Found by the same
  model checking; not reachable on x86.
- **Attaching Linux's vendor runtime again replaced every device slot**, a held one included;
  each slot now keeps the runtime it was made through.
- **A device lost where only the hand-over noticed was never found again.** A removed device
  can go on accepting decodes; the loss then showed only when a picture was taken, the take
  dropped that picture and left the decoder to its next unit, and the session handed out
  nothing again. A take that finds the device gone now ends the decoder as a decode that does,
  and the device is found again. Found by restarting a GPU mid-stream; the test for it failed
  first.
- **The example client's window stayed dark once its toolkit's device was lost**: the
  toolkit's remake could never make its swap chain, the old one living on until the context
  is cleared and flushed, and a loss found at the back buffer was not acted on. Its context
  now clears and flushes, remakes on a loss found either way, and tries a failed remake again.
- **The example client's title named the system decoder's pictures planes** whatever they
  were; it says the kind the last picture came as now.
- **The network soak test's sender turns until its receiver stops**: on the CI runner it lost
  its last 25 of 21,513 messages with every datagram sent received, because the sender stopped
  turning when it stopped queuing and what it had accepted but not yet paced out never left.
  Every core loaded here reproduced it three runs in four; the sender turning through the
  settle delivered every message in six of six.
- **The picture queue could free the newest picture unseen** (*2026-09-29*, found reviewing
  this step): a take frees every older published slot, and freed one it had looked at as
  older after the producer had stolen it and published it again as the newest; the next take
  found nothing newer. A slot's state and its publish sequence now share one word, so every
  exchange compares the publish it looked at. A new model check failed first; the ring's other
  models pass unchanged.
- **A session nobody placed left a lost GPU at the search's first look** (*2026-09-29*): it
  took the first GPU offered a quarter of a second after a loss, before the GPU that drives the
  display -- nearly four seconds to restart here -- could come back, and stayed on the other GPU
  for good. The search now looks for the same hardware alone, for five seconds rather than
  ten, and a session nobody placed takes another GPU only when it has run its course.
- **A picture gate kept sixteen bits of its backing's generation and was compared against all
  thirty-two** (*2026-09-29*): past 65,535 device opens in one session no picture of textures
  would have been handed out again. Both sides take the low bits now, compared in their wrapping
  order.

### Measured
- **Every committed clip decodes bit for bit through the textures** on the NVIDIA, the Intel
  card and the AMD, read back through the handles on a second device, by both routes; three
  breaks of the shader each fail their own plane. A picture is finished 0.35 ms after its
  submit at 720p on the NVIDIA, 0.8 on the Intel card, 3 to 4 on the AMD; the submit costs the
  decode thread 50 to 150 us.
- **No picture is handed out unfinished**: a consumer reading every acquired picture back
  through its handles found each one whole on all three GPUs, back to back and at 120 a
  second, and beside another process holding the AMD's video engine at 100 %. With the gate
  ignored, 97 of 120 were read unfinished.
- **From an established host at 2560x1440, ten minutes of each codec by handle on each
  GPU**, and ten-bit and full chroma at both depths by handle on the NVIDIA and the Intel
  card from a second host, nothing refused and no picture skipped in the full-chroma legs.
  **Where the renderer is on the GPU that drives the display, the handle is the faster
  route**: in one session with the kind switched every twenty seconds, 2.2 to 2.7 ms from a
  picture's arrival to the screen against 3.5 to 3.6 by planes, and a quarter of the
  processor time planes take. **A renderer moved to another GPU to open the textures pays for
  every frame's crossing to the display**: 9.7 ms on the Intel card against 5.4 for planes
  drawn on the display's GPU. The presentation's own mode moves either kind by about a
  millisecond, so runs are compared within a session. On the AMD the handle route took more
  processor time than planes, 13 to 15 % of a core against 4 to 6, not yet explained.
- **The device lost by restarting each GPU's driver mid-stream**: drawn again within one to
  three seconds on each, and a restart of another GPU survived too.
- **Measured and not kept**: a read-back wait sleeping on the fence rather than in the
  mapping, whose calls cost more processor time than the one driver's mapping spins; the
  device unpacking full chroma at ten bits, whose planes cost the Intel card's link more than
  the unpacking saves.

## 2026-09-28 - SDK: the rumble event's motors are low and high

### Fixed
- **The header compiles after the platform's own headers on Windows.** `lowlat_rumble_event`
  named its motors `large` and `small`, and one of Windows' headers defines `small` as a
  macro, so a C or C++ program that included them whole -- as most do -- could not include
  this one after them. The motors are `low` and `high` now, named by frequency as the
  platform's gamepad interfaces name them: `low` is the large motor, the byte `large` was. No
  byte moved, and no minor: nothing was added ([06 §11](06-api.md)).

### Changed
- **The library's gates compile the header after the platform's own headers on Windows**, as C
  and as C++, warnings as errors; the check failed on the old name before the rename.

## 2026-09-27 - W1.3: the system's decoder on Windows, read back to planes

### Decided
- **The system's own declarations are generated from its headers**, committed with the
  generator's layout checks as the vendor interfaces' are, and the libraries loaded at run
  time: the system crate this workspace uses carries none of the video interfaces.
- **The decoder is wired into the client in this step**, for planes: the open kind on Windows,
  first in the automatic order ([10 §5.2](10-client.md)). Its table needs a device name per
  GPU, so **a GPU named by its identity** moved here from W1.4.
- **A picture read back to planes is waited for in its read-back**, as on Linux, the wait
  sleeping on the device; the rule that the decode thread never waits is the handle kind's.
- **A decoder nobody placed settles on the high-performance GPU**, from the system's own
  ordering where it has one and its plain enumeration where it does not.

### Changed
- **The system's video decoding interface decodes on Windows** from the jobs the readers
  already stage, the slices in the short form, the scaling lists in the coded order, a
  read-back through a staging texture; full chroma where the device builds it, into the
  packed layouts the open stack's read-back unpacks, which now live where both backends
  reach them.
- **The Windows client opens it**: `LOWLAT_DECODER_OPEN` and `LOWLAT_DECODER_AUTO` settle on
  it on the GPU named or the high-performance one, then software; `lowlat_enum_decoders` has
  a slot per GPU, labelled with its maker and carrying its name and driver version. A GPU is
  named `luid:HIGH:LOW`; a name no GPU has is refused as the device, the choice kept. No
  minor: the header's words for the device gain their Windows meaning.
- **A virtual display's adapter is not offered**: the system enumerates it under the name of
  the GPU it renders on, with an identity of its own, and a device made on it works, so
  nothing failed to reveal the duplicate; the kernel's adapter type tells the two apart.
- **A paced probe of the read-back's wait** beside the clip test, for a named clip on a
  named GPU with a gap between units.

### Measured
- **Every committed clip decodes bit for bit** on an NVIDIA RTX 5060, an Intel Arc A380 and an
  AMD integrated GPU on the first run; full chroma on the NVIDIA and the Intel, refused as
  fatal on the AMD. Each new check failed when broken: the lists left raster, the chroma
  planes swapped, ten-bit pictures read as eight.
- **From an established host at 2560x1440, ten minutes of each codec on each GPU**: on the
  NVIDIA the read-back's wait is 1.8 ms (H.264) and 2.1 (HEVC) at the median, arrival to
  present 3.2-3.5 ms, 11 % of a core -- against the software pair's 4.4 and 7.0 ms at 22-27 %;
  on the Intel 3.4 and 3.0 ms, arrival to present 5.2-5.4, 5 %; on the AMD 8.9 and 11.8 ms.
  Ten-bit and full chroma with the full range from a second host at 1920x1080 on the NVIDIA;
  four decoder moves mid-session, each back within the second.
- **The AMD's video engine runs at a low clock under a decode that idles between pictures**:
  HEVC at 1440p takes 5.9 ms back to back and 12.6 with any gap; another stream keeping the
  engine busy halves it, through the vendor's own runtime or this same interface alike.
  Recorded, not pursued.
- **The wait sleeps**: the decode thread ran for about 1 % of its wait on the AMD; one
  NVIDIA driver's map spins about 60 us of each 0.3 ms wait before it sleeps.
- **The Intel card, refitted 2026-09-28**, closes the step: on a clip at 1440p it decodes in
  2.7 ms (H.264) and 2.3 (HEVC) back to back and 3.4 and 2.9 with a gap between pictures -- no
  low clock of the AMD's kind -- and its wait sleeps, the thread running about 3 % of it. Its
  kernel type reads as the discrete GPU of a hybrid pair; the system's high-performance order
  is then the NVIDIA, the Intel card, the integrated GPU. One of its sessions lost everything
  from the host at once at 205 s, the path or the host rather than the decoder, and was rerun.

## 2026-09-27 - W1.2: the seam, the software decoder and the demo on Windows

### Decided
- **On Windows the host slots reserve their range and commit as a picture reaches**
  ([10 §4](10-client.md)). That system charges committed memory whether it is touched or
  not, and a zeroed allocation of the slots' reserve -- free resident, as on Linux -- was
  charged whole at the first picture: 384.8 MiB at the default ceiling, measured. Each slot
  is committed as far as the picture laid out in it reaches, never less while the queue
  lives, and a commit the system refuses refuses the picture whole.
- **The library's gates run on Windows**, with the platform's own compiler and export dump
  found in the Visual Studio installation, so they need no developer prompt; and **the client
  half gets its own deliberate panic**, `lowlat_client_debug_panic` (minor 18), because a
  library carrying the client half alone -- a Windows build, or the client-only build on
  Linux -- had nothing on it to prove containment with. The handle kind of W1.4 becomes
  minor 19.
- **The demo keeps a makefile per platform's make**: an nmake `makefile` beside the GNU one,
  which the toolkit itself does too.
- **The toolkit's Windows build takes its Vulkan shader compiler from the path**, as its
  Linux build does, so no executable is carried in the tree.

### Changed
- **The seam, the decode thread, the decoder table and the picture queue build and run on
  Windows**, each over a module of the same names as Linux's. The decoder there is the LGPL
  pair, found by the platform's names; the table is its one slot, and the other kinds and
  the handle kind are refused as not in the build until their steps. The queue's device half
  is Linux's module; Windows has no device slot yet.
- **The library builds on Windows** as a DLL with its import library, carrying the client
  half alone: `lowlat_features` reports what was built, not what was asked, and the host
  half keeps the features' guards in the header.
- **The gates' header comparison is by lines**, since a checkout may give the file the
  platform's own line endings; the harness drives each half the object carries rather than
  requiring the host's; the library the gates build keeps the configuration's flags unless
  the environment names its own, since an empty environment variable replaced them and
  dropped the static C runtime.
- **The demo builds with Visual Studio**: its threads are the toolkit's, its clock the one
  the library stamps arrivals on (the performance counter there), its memory line says the
  commit beside the working set on Windows, and the pad facts and raw pads are Linux's. Its
  title named the software decoder "no decoder"; it says software now.
- **The idle loop's wake test is judged by the middle of five windows**: on the CI runner
  one 300 ms window woke 13 times for 11 deadlines, which spurious wakes explain, while a
  polling loop or one acting on its pre-wait clock is over in every window. A loop capped at
  a millisecond's wait still fails it. **CI's Windows tests now run every crate past a
  failure in another**, since that flake had stopped the job before the library's own gates.
- **The demo leaves and quits on Ctrl+Shift+Q**, as closing its window does.
- **The demo destroys its window before the library's handle.** On Windows a window's
  destruction raises its own focus change, synchronously, and the demo's handler for it
  releases what the host holds -- through a handle already destroyed. Closing the window
  could hang the process in the handle's lock, or end it two minutes later for heap
  corruption; whether it did depended on what the heap had done with the memory.

### Measured
- **From an established host over the internet**, at 2560x1440, eight-bit 4:2:0 in the
  video range, on a direct path over IPv6, through the LGPL pair (FFmpeg 8) on the
  development machine's processor and drawn through Direct3D 11:
  - **H.264, ten minutes**: 40 pictures a second on average, the host's own rate, up to 120;
    decode 4.4 ms at the median and 6.9 at the 95th percentile, the copy out 0.15; arrival
    to present 6.6 ms at the median of the per-second means and 7.8 at the 95th; a round
    trip of 14 ms; 22 percent of one core for the whole process. A second run of seven
    minutes: decode 4.5 and 6.6 ms, 15 percent.
  - **HEVC, ten minutes**: 33 pictures a second on average; decode 7.0 ms at the median
    and 10.0 at the 95th percentile, the copy out 0.2; arrival to present 9.4 and 11.0; a
    round trip of 11 ms; 27 percent of one core.
  - **Memory committed**: 23 MB after creation; 135 MB at the first picture and 142 after
    ten minutes in H.264, 148 and 150 in HEVC, of which the picture slots are 21 MiB.
- **The path dropped one direction mid-session, three times** (at 83, 87 and 470 s of HEVC;
  a run of 150 s and the ten minutes above did not). From one moment nothing this client
  sent reached the host while the host's datagrams still arrived here, so the session ended
  as undeliverable 15 s later, as designed. The third was captured at both ends: this
  machine's count of datagrams sent kept climbing, and none arrived where the host's capture
  sees its network card. **An established client does the same over the same path**: after
  29 minutes its flow toward the host stopped arriving there too, and the host dropped it
  alike, two minutes on where this client ends at fifteen seconds. So the loss is past this
  machine's network card -- on the path, or in the host's own card before its capture -- and
  not in this client. At about one event in thirteen minutes, H.264's seventeen clean
  minutes say nothing about the codec.
- On Windows the workspace's 792 tests pass, 17 ignored, the library's gates among them
  against the shipped DLL; on Linux 1106 pass and the two dual-stack name tests fail under
  WSL as before, its hosts file naming no IPv6 loopback. Each new check was broken once and
  seen to fail.

## 2026-09-26 - W1.1: the network shell on Windows, on the completion port

### Decided
- **The network crate's Windows module alone**; the seam and the library's client half move
  to W1.2, since the seam chooses and opens the decoders that step writes for the platform
  ([impl-plan-windows.md](impl-plan-windows.md)).
- **The system's own declarations** for the socket, the completion port and the interface
  walk, declarations only and linked by name with no import libraries: the system writes
  several of those structures after a call has returned, where a layout of ours that was
  wrong would be silent corruption rather than a build error.
- **The plain completion port, and registered I/O only if it measures better.** A socket
  made for registered I/O refuses the ordinary calls, so it would be a second module, sends
  included, beside the plain one that a system refusing registered I/O needs anyway. The
  figure it has to beat is below.
- **The established path is marked per destination on Windows** ([02 §5](02-io-shell.md)):
  an audio-video flow through the system's QoS service, loaded at run time, which carries
  class selector 5 on the wire and the video access category on a wireless link. A
  per-socket type of service is not set there: the system accepts it and sends zero.

### Changed
- **The shell, the guest loop, the socket and the sends build and run on Windows**, over a
  platform module of the same names as Linux's: message receives posted into 256 slots
  pinned for the socket's life and taken up to 256 a call, skipping the port on synchronous
  success; the wake as an entry on the same port behind an armed flag, and a wake taken
  outside a wait kept for the next; teardown cancelling every posted receive and taking each
  back before the storage goes; the option set as the system takes it -- dual stack first,
  the discovery pair against fragmenting, both unreachable reports off -- and the claimed
  source and the segment size as control messages on the message send.
- **The shell asks the platform to mark the established path** once per destination, the
  relay's server on a relay attempt. The service marks the wildcard-bound socket only
  connected, so Windows asks with the socket connected for that one call and disconnects it
  again; Linux, which marks the socket at open, does nothing.
- **Test fixtures that were Linux's facts are per platform**: the refused destination (the
  limited broadcast on Linux; Windows sends that and port zero without a word, and refuses
  the unspecified address) and the pinned source (Linux holds all of 127/8; Windows holds
  127.0.0.1 alone and keeps a claimed source on its own interface, so there the pin is shown
  by the refusal of a source the host does not hold). The soak runs on Windows, counting
  handles where Linux counts descriptors, with the per-message sequence as its loss check
  where the system keeps no per-socket drop count; the browser-shell pair runs there too.

### Measured
- On Windows, natively: the network crate's 65 tests, the soak and the browser-shell pair
  pass; 200 connect and teardown cycles leave handles, threads and the working set flat; a
  five-second stream of 49,486 messages at 9,897 a second arrives with no gap, allocates
  nothing in steady state, and wakes on a timeout 7 times a second against a ceiling of 100.
  The workspace: 762 tests pass, 16 ignored. Each new check was broken once and seen to fail.
- The completion port's wait asked for 1 ms lasts 16.0 ms at the default timer resolution
  and 2.0 ms with it raised, and asked for 10 ms, 10.5; a posted entry reaches its waiter in
  11 us at the median.
- The receive path hands over a keyframe-sized burst of 2550 datagrams of 1200 bytes, queued
  on the socket, in 1.77 ms at the median, 2.41 at the 95th percentile and 2.64 at the 99th:
  695 ns a datagram. Linux's batched receive hands over the same burst in 1.36 ms at the
  median, 534 ns a datagram, in a virtual machine on the same machine.
- The mark, over the development machine's own wireless link captured at both ends: a
  per-socket type of service reaches the wire as zero; the flow's datagrams leave with
  class selector 5 and the video access category and arrive past the access point unchanged,
  from any source the send claims; beside a 250 Mbit/s upload from the same machine they
  cross the air in 1.0 ms at the median and 20 ms at the 99th percentile against 25 and 181
  unmarked, and on an idle link the two are the same.
- Nothing on Linux behaves differently: 1106 of the same 1108 tests pass (83 ignored), every
  lint, the format and the ASCII check, on a clean Linux checkout in a virtual machine, where
  the two tests that need a localhost answering on both address families fail as they would
  on any machine whose localhost answers on one.

### Corrected after CI
- **The teardown test shows the wake by why the loop left, not by the clock.** CI's Windows
  runner measured a teardown at 343 and then 28 ms against a 25 ms bound. The same test
  under load here put the time in the thread waiting a whole scheduling quantum -- two clock
  ticks, 31 ms -- for a processor, with the wake landing in microseconds and the socket and
  its storage released in 0.6 ms; one woken loop saw the stop only after the wait cap, so a
  clock cannot tell woken from timed out there. The test now asserts that the stop reached
  the loop as a wake, and bounds the whole teardown at a second against a hang.
- **The burst tests gather what Windows completes over a short time**: a wait returns with
  the receives completed so far, measured at 17 to 25 of a 32-datagram burst and 3 of an
  8-datagram segmented one under load. Linux's batched receive is still held to taking a
  queued burst in one call.
- **The rounded-up wait is judged by the middle of ten waits**: a single wait on the CI
  runner ended under half a millisecond, which a spurious wake -- permitted by the wait's own
  contract -- explains, while a hot poll returns within microseconds every time. The bound is
  250 us, ten times a poll and well under any wait of a millisecond.

## 2026-09-26 - W1.0: the client's driver and its hermetic session build and pass on Windows

### Changed
- **What the seam says has a module of its own**: its events, outcomes and errors, the pipe
  it asks for, what the answer said, and what reaches the session loop from outside it. The
  driver, the feed, the sound and the input build for Windows on it; the seam itself, which
  opens the socket and runs the shell, is built with the shell
  ([impl-plan-windows.md](impl-plan-windows.md) W1.1), and the library's client half with
  the seam.
- **The host's negotiation and packetiser, and the injection crate's events, pads and usage
  table, build for Windows**; every platform module stays Linux's.
- **The C runtime is linked statically on Windows** ([07 §10](07-platforms.md)), by the
  workspace's configuration. The environment's compiler flags replace the configuration's
  rather than adding to them, so CI's Windows job names the static runtime again.

### Measured
- On Windows, natively: the client's 40 tests, the hermetic session's 16 (the open-stack clip
  tests are Linux's), the negotiation and packetiser's 23 and the injection crate's 63 pass,
  705 tests in all, and a test binary imports no C runtime library. The hermetic session
  through the software backend decodes its clip frame for frame, 477 pictures, against an
  LGPL build of the pair.
- The primitives beneath it, on the same machine: an address wait asked for 1 ms lasts 16.0
  ms at the median with the default timer resolution and 2.0 ms with it raised; a wake
  reaches its waiter in 6 us at the median and 24 at worst; the precise sleep lands within a
  microsecond at the median, and raising the resolution takes its 99th percentile at 5 ms
  from 502 us late to 11; the loader refuses a library in the current directory or on the
  search path by name.
- Nothing on Linux behaves differently: the same 1107 tests (82 ignored), every lint, the
  format and the ASCII check, on a clean Linux checkout in a virtual machine, where the two
  tests that need a localhost answering on both address families fail as they would on any
  machine whose localhost answers on one.

## 2026-09-26 - W1 planned: the Windows client

### Decided
- The client decodes on the GPU the application names, which is the one it renders on, named
  on Windows by its adapter identity ([impl-plan-windows.md](impl-plan-windows.md) W1,
  [10 §4.2](10-client.md)). A renderer on another GPU than the display pays a copy of every
  presented picture across the bus, so the application keeps its renderer on the display's
  GPU and the library follows it.
- A picture of the handle kind is one shared texture per plane, in the legacy form a renderer
  in the same process opens, and says which GPU it is on. It is finished on the device before
  it can be acquired: the decode thread queues its work and a signal of the library's fence
  and moves on, and only an acquire sleeps on the fence. The release fence keeps its one kind.
- Each slot carries its own backing, so a session can move to another GPU, switch planes and
  handles at the next picture with `lowlat_client_set_frame_kind` and no keyframe, and
  survive the loss of its device. Minor 18 when it is built.
- The automatic order is D3D11 video decoding from the library's own readers, NVDEC, AMD's
  AMF and Intel's VPL (later), an LGPL libavcodec pair on D14's terms, and the system's own
  decoder in software only ([10 §5.2](10-client.md), [00 D14](00-overview.md) amended). W1
  builds four of them.
- The hermetic session runs on Windows, in CI too; the library and the demo link the C
  runtime statically; the client ships as a zip; the demo's toolkit gains a GPU choice and a
  pad's feature reports.

## 2026-09-26 - Drivers: the display bindings regenerate to what is committed

### Fixed
- **Regenerating the device bindings reproduces what is committed.** The structure a surface
  is imported through on the display interface, and the memory type that names it, were
  written by hand at the end of the generated file, and the generator deleted them: the next
  regeneration would have failed the build. They are generated now, from the header beside
  the display one, with the layout assertions every other structure carries. What no vendored
  header declares -- the kernel's format codes, and names for the descriptor's inner
  structures and array lengths -- moved to a hand-written module beside the bindings.
- **Two memory types had the wrong values.** The kernel buffer and the older PRIME memory
  types were written into the generated file as 8 and 16; the header defines them as
  0x10000000 and 0x20000000. Only the listing of a surface's import paths read them, and it
  never named either path. On the open-stack driver here it now names the older PRIME path
  on the two surfaces that offer it.

### Changed
- The generated bindings are marked as generated for the repository host, so review diffs
  collapse them and the language count leaves them out.

## 2026-09-26 - W0.4: the client's decoders chosen and opened by the platform

### Changed
- **The decoder the client settles on is chosen by a platform module**
  ([07 §10](07-platforms.md)): the automatic order and the devices it walks -- render nodes,
  the card behind one, the machine's own codec library -- the decoders the decode thread opens
  on them, and the decoder table an application lists. The seam, the decode thread and the
  queue around them are written once. What a client opened says which backend it is through
  an accessor, which the library's status reads rather than naming the platform's variants.
- The device-backed picture slots are left as they are: on Windows they become shared
  textures and a fence, the handle kind the boundary appends, which is the client's phase.

### Measured
- Nothing on Linux behaves differently: every test the client and the library had passes
  unchanged.

## 2026-09-26 - W0.5: the host's frame loop and guest loop make no system call of their own

### Changed
- **The frame loop waits for a present through the display** rather than polling the
  display's descriptor itself; what a wait means -- a present, something else, nothing in the
  time -- is the display's to say, and the loop's pacing is unchanged.
- **What a stream is built on is a platform module** ([07 §10](07-platforms.md)): the encoder
  that shares the capture's device, the one the display's device is served by, the choice
  between them and the full-chroma census. The rebuild, the degrade and the frame loop are
  written once and call it.
- The display's shared types -- the outputs it lists, a pre-flight's answer, what a capture
  produced -- sit apart from the Linux display, which the rest of the host names only through
  them and the display itself; where an output sits in the desktop moves to the capture
  crate's root.
- The guest loop names the devices a guest's input lands on through the injection crate's
  root, where the platform decides what they are.

### Measured
- Nothing on Linux behaves differently: every test the host and the library had passes
  unchanged, and the loop's vblank wait keeps its three outcomes exactly.

## 2026-09-26 - W0.6: the whole workspace builds for Windows, and CI holds it there

### Added
- **A Windows job in continuous integration** ([08 §12](08-testing.md)): lints as errors
  and the tests, over the whole workspace. Per-platform code is a module of the same name on
  each platform rather than a trait, so this build is what holds the two sides to one shape.

### Changed
- The crates with no Windows side yet -- capture, encode, inject, the host, the client and
  the library itself -- build empty on Windows rather than failing, and their Linux-only
  dependencies (the display interfaces, the graphics loaders, `libc`) are Linux's alone.
  The service and the shell's fixture endpoint are a small program in front of their Linux
  body, which elsewhere says it is not built for the platform and exits. Nothing on Linux
  changes: the header the library generates is byte for byte what it was.

### Measured
- The whole workspace builds, lints clean and passes its tests for Windows, run here under a
  compatibility layer (libraries, programs and tests; the examples, which probe Linux
  hardware, are left out).

## 2026-09-26 - W0.3: the device interfaces and the decoders build for Windows

### Changed
- **The vendor interfaces' bindings are generated per platform**, Linux and Windows side by
  side and chosen when the crate is built. Windows gives `long` four bytes where Linux gives
  it eight, which moves every structure holding one, so one set's layout assertions cannot
  compile on the other. The Linux set is byte for byte what it was. The generator reads the
  MinGW system headers for the Windows set and defines the 32-bit calling-convention keyword
  away, which on the 64-bit platform changes nothing and without which every entry-point
  type of the compute runtime is dropped without a word.
- The compute runtime's descriptor interop -- an allocation exported for the handle path, a
  capture buffer imported for the encoder -- is a module of its own, which exists on Linux;
  a Windows half takes the same place with that platform's handles.
- The open stack's interface and its decoder exist on Linux alone. The vendor runtimes and
  the codec libraries are opened by their Windows names there, and the vendor decoder's
  creation fields take the platform's own `unsigned long` rather than eight bytes.

### Measured
- Both crates build and pass the lint for Windows. Their tests, and the core's and the
  crypto crate's, pass there, run here under a compatibility layer: both readers read every
  committed fixture and hand out every picture in order, as on Linux.

## 2026-09-26 - W0.2: the IO shell's system calls apart from the loop

### Changed
- **One module per platform under the shell** ([02 §6](02-io-shell.md)): the socket and its
  options, the wait and batched receive, offload and source-pinned sends, the wake and the
  interface walk, chosen when the crate is built and holding every `unsafe` block the crate
  has. The loop, the send batching, the attempt thread, the port walk, the address choice and
  the browser transport are written once above it. The crate no longer compiles to nothing
  off Linux: the browser transport and the address filters build for Windows today.
- The receive storage belongs to the platform with the socket and the wake, because on a
  completion port the wait is the receive and pre-posted storage lives exactly as long as its
  socket. The public surface is unchanged except for three items nothing used: the readiness
  wait on a bare socket, the socket's raw descriptor and the public receive batch.

### Measured
- Every test the shell had still runs, now in the module that owns what it checks; the
  receive tests go through the loop's own receive path, which makes them the contract the
  next platform's module meets. Nothing on Linux behaves differently.

## 2026-09-26 - W0.1: the shared primitives on Windows

### Changed
- **The address wait uses the system's own primitive on Windows** ([02 §3](02-io-shell.md)).
  It was a table of mutex-and-condvar buckets, which the picture queue, sound and the unit
  pool all wait on. Other platforms keep the table.
- **Each library handle raises the timer resolution for its life** ([02 §2](02-io-shell.md)),
  host and client alike, released after the handle's threads are joined. Nothing requested
  it before, and every wait's timeout would have landed on the system tick.
- `arrived_us` reads the performance counter on Windows rather than zero; the ABI text says
  which clock ([06 §3b](06-api.md)). No layout changes.
- Libraries load from the application's and the system's directories, and a library named
  by full path resolves its own imports beside it; never from the current directory or the
  search path.

### Measured
- The common tests pass on Windows, run here under a compatibility layer, loader and clock
  included. With the wake removed, the wake test's waiter runs to its 10 s timeout.

### Added
- [impl-plan-windows.md](impl-plan-windows.md): the platform seams (W0), then the client and
  the host.

## 2026-09-25 - Records sealed by a vetted library, lent to the core

### Changed
- **A live session's records are sealed and opened by `ring`** ([01 §4.1](01-protocol.md),
  [00 D4](00-overview.md)). Host and client both key a session's cipher on the thread that
  runs it (`lowlat_crypto::Record`) and lend it to the core's envelope (`Envelope::lent`).
  The core keeps its portable cipher as the reference, and for its own tests, simulator and
  fuzzing: the library always brings a random source, which the core must be unable to
  reach. Through the envelope, AES-256, on the development machine: a 1200-byte datagram
  seals in 147 ns and opens in 133, against 692 and 689; a 64-byte one in 59 and 58, against
  84 and 68; the 99th percentile within 3 ns of the median throughout. A four-guest session
  at 40 Mbps spends a quarter of one percent of a core on it rather than 1.2, and the
  client's receive about a fifth as much as before.
- `ring` 0.17 was already in the graph as the signaling TLS provider; it now links into both
  halves of the library too. Nothing new is duplicated and the licences are unchanged.

### Measured
- The lent cipher writes the records the portable one writes, byte for byte, at every length
  from empty through 300 bytes, at each side of the group boundaries past it and at a full
  datagram, under both ciphers, and each opens the other's; a record touched in its counter,
  its tag or either end of its body is refused. Each check was shown failing with its part
  broken: a seal under the wrong nonce, an open that accepts anything. Live, the client
  streamed from both established hosts, sound and video, with every record through it.
- **Live on this host, rebuilt with it, both ciphers.** Under AES-256: our client, then the
  established Android and macOS clients beside it, three guests at once for two and a half
  minutes. Under the legacy 128-bit cipher: the established Android client of an older
  generation, which offers no media key, for three and a half minutes, and our client asking
  for it. Every session carried video and sound; none had a datagram refused, a resend
  asked or a sound packet dropped, and the established clients each left cleanly.

### Added
- The demo's `LOWLAT_LEGACY_CIPHER` offers no media key, so the session takes the legacy
  128-bit cipher, keyed from the host's certificate digest, as an older client's would. The
  library has taken the request since its first client release; the demo never asked.

## 2026-09-25 - Demo: the toolkit's websocket reader hands out whole messages

### Fixed
- **A signaling message sent in fragments reaches the demo whole.** The vendored toolkit's
  reader took one frame for the message: a text frame without its final bit came out as
  though whole, cut short, and the continuation frames after it were dropped. That fits the
  answer the demo lost twice to a parse error, at byte 259 and 275 of a 742-byte message; it
  was never caught happening live. The reader gathers the fragments now, answering pings,
  noting pongs and taking a close that arrive between them; the change is recorded in the
  toolkit's provenance file. When a message still does not parse, the demo prints its
  length, which tells a message cut short from a malformed one.

### Added
- `make -C examples/client check`: the reader against a loopback server that sends a
  message whole, an answer's length in three fragments with a ping and a pong between them,
  one whose last fragment comes 200 ms late, a binary one, an empty one and a close. Before
  the fix it handed out the answer's first 259 bytes; CI runs it after building the demo.
  Live after the fix, 27 attempts across both established hosts all came up.

## 2026-09-25 - C5: the handle path's copy is waited on asleep

### Changed
- **The vendor backend's copy into a device slot is waited on asleep** ([10 §4](10-client.md)).
  It was waited for on its stream, and a wait in the vendor's context spins by default: the
  decode thread held a core for the whole copy, and on a machine whose cores were all busy
  it was preempted mid-spin and saw the end a scheduling slice late. An event made to block
  is recorded behind the copies and waited on instead. Back to back at 2160p, paced at 120
  pictures a second: 110 us of CPU a picture down to 32, for 20-30 us more wait; with the
  decode thread and two busy threads on two cores, the 99th percentile was 5.3-6.2 ms in
  three runs of four before and 1.6-1.8 ms in every run after.

### Measured
- **Where the vendor backend's waits spin, and why the context keeps its flags.** The
  interface's own wait for a decode sleeps (30-40 us of CPU across a 0.44-1.65 ms map); only
  our copy waits spin. Telling the whole context to sleep halves the planes route's CPU but
  slows its read-back, which the driver stages through its own buffer in chunks and waits on
  each: 332 -> 446 us a picture at 1080p and 1003 -> 1424 at 2160p. Reading back into
  page-locked memory with a sleeping wait takes the staging out: 26 us of CPU a picture at
  2160p where the route spends 1023 today, at the same 1.0 ms, and a 99th percentile of
  2.5 ms on two busy cores against 5.9. It is written down in the client plan as later work,
  since it changes how the picture queue's slots are backed.

## 2026-09-25 - C5: a stream silent about reordering stays in time past a frame number wrap

### Fixed
- **A stream that says nothing about its reordering stays in time past its frame number's
  wrap** ([10 §5.1](10-client.md)). Under order counts that follow the frame number, the
  count restarted low at the first wrap: the offset that carries it on was derived after
  the frame number it is compared against had been replaced. A stream that declares its
  reordering never showed it; one that declares nothing took every later picture for a late
  one, and its output stopped for sixteen pictures and then ran sixteen behind for the rest
  of the session, 133 ms at 120 pictures a second. The vendor encoder at its defaults writes
  such a stream; this host's three encoders and the established hosts tried here declare
  their depth. A clip of it, 300 pictures past the wrap at 256, joins the fixtures: it held
  unit 257 back before, and decodes to the reference on both device interfaces and the
  software backend after.

### Changed
- **The demo keeps its window's size rather than asking the display on every pass.** The
  picture's rectangle asked for it every millisecond, a round trip to the display each; it
  is read once the window exists and again on the toolkit's size and move events. Live on a
  headless display against an established host, the event loop woke 742 times a second
  where it had 1435, and a resize still refits the picture.

## 2026-09-25 - C5: a new attempt starts from nothing the last session left

### Fixed
- **Attempts follow one another on one handle** ([06 §3b](06-api.md)). The next attempt read
  as over until its session came up, was handed the last session's untaken events under its
  own name, and carried that session's figures and up to four of its access units. It
  starts on fresh figures now -- connecting, every count from zero -- with the event queue
  and the unit pool emptied.
- **The demo no longer spins while no session is up.** Its sound and presenting threads
  asked the library to wait, were answered at once and asked again: 1.2 s of a core at
  every connect. They wait themselves now; the sound thread spent 24 ms over a
  ninety-second run with three connects.

### Added
- The demo visits several peers in turn on one handle: `LOWLAT_PEER` takes a
  comma-separated list, each held for `LOWLAT_SECONDS` and left for the next.

### Changed
- **The demo's signaling socket lives as long as its attempt's negotiation.** It stayed
  open for the whole session, was read on every loop pass, and a clean session ended by
  withdrawing its offer. It closes once the path is established, the offer withdrawn only
  for an attempt that never came up, and each attempt opens its own; live, three attempts
  across two hosts held theirs for one to three seconds each.

### Measured
- The demo on one handle through an established host, the same host again, then a second
  one: the first and third came up, and between them the status read connecting with every
  count at zero and the thread count fell back to its idle ten. The second attempt's answer
  arrived unparseable and was lost; thirteen more attempts with the signaling frames
  logged all came up. See the client plan's C5 item.

## 2026-09-25 - C5: a second session waits for its pictures; a departure ends with its loop

### Fixed
- **A second session on one handle waits for its pictures** ([10 §4](10-client.md)). A
  departure closes the picture queue so no waiter is stranded, and nothing opened it again:
  after a reconnect every `lowlat_client_acquire_frame` came back at once, 4 us where the first
  session's waited its 100 ms, and a renderer paced by the wait would spin. The next attempt
  reopens the queue from its offer on, and lets go of a picture the last session left
  untaken so the new session's first acquire is never handed it.
- **A departure ends when the session's loop does.** The leave waited while the loop looked
  alive, and alive meant only that no stop had been asked for, so every departure ran to the
  cap on its grace: `lowlat_client_end_connection` took 501 ms on an established session,
  where the loop returns after 263.

## 2026-09-25 - C5: a departure holds nothing else up

### Fixed
- **A call made while the session leaves is answered at once** ([06 §3b](06-api.md),
  [10 §10](10-client.md)). `lowlat_client_end_connection` held the handle's lock through the
  departure's grace and both joins, half a second on an established session, and every other
  call takes that lock, so input, status and acquire made on another thread meanwhile waited
  the whole of it. The attempt is taken out under the lock and left outside it: a status read
  50 ms into a departure answered in 451 ms before and 7 us after. Until the departure is
  over a new attempt is refused with `LOWLAT_ERR_ALREADY_STARTED`, because the leaving threads
  share the unit pool, the picture queue and the sound pool with the next session.

## 2026-09-24 - Packaging: an install finishes with the login alone

### Fixed
- **The login tool takes the answer a successful login is given.** A created session is
  answered 201, and the tool took only 200, so it reported the login refused, left the
  session it had created on the account and never configured the service. Found by the
  first install on a distribution other than this one's; either answer is taken now.
- **The service needs the session and nothing else** ([impl-plan.md](impl-plan.md) Phase
  12). The configuration file ships the signaling server empty and the login fills in the
  session alone, so a new install stayed "not configured" after a successful login. An empty
  server is the public service now, a name without a scheme is a secure socket as before,
  and the service's message names the session as the one thing missing.

### Added
- **`packaging/install.sh`**, for a distribution without the package: the package's files
  at the package's paths and modes, the configuration kept when it exists, the service
  enabled and restarted and the session side's units enabled for every user;
  `--uninstall` removes all but the configuration, and `DESTDIR` stages the files for a
  distribution's own recipe without touching the machine. Staged, the tree matches the
  package's; run here as root, it replaced the packaged service, which came back up with the
  server left empty, advertised itself, and served a guest.

## 2026-09-24 - C5: the full range is the application's to ask for; minor 17

### Fixed
- **The declaration no longer asks for the full range on every application's behalf**
  ([01 §11](01-protocol.md), [06 §3b](06-api.md), [10 §7](10-client.md), minor 17). Bit 3 of
  a declaration, set on every attempt as a base flag that meant nothing, is full range: an
  established host on the vendor's encoder codes the full range when every seat sets it and
  the video range otherwise, measured on the same picture minutes apart, 8 percent of luma
  below 16 with it and 0.2 without. Each picture has said its range since minor 15, but a
  renderer that never reads it drew those pictures darker. `lowlat_client_video_config.
  full_range`, the reserved byte until now, is the application's word that its renderer
  takes it: declared as asked and never masked by the decoder, which decodes either range
  alike; zeroed, the video range.

### Changed
- `FLAG_BASE` is `FLAG_FULL_RANGE`. The host behaves as before: it puts the bit into every
  declaration it records, as its mark that a seat has declared, and codes the video range
  whatever is declared. What it owes is in [impl-plan.md](impl-plan.md) Phase 11.
- The demo asks for the full range, since its renderer takes it; `LOWLAT_FULL_RANGE=0` asks
  for the video range.

### Corrected
- 01 §11's flag table, 10 §4 and 06 §3b: bit 3 is full range, and the range is asked for by
  the client and decided by the host rather than chosen by the host unasked.

## 2026-09-24 - C5: every picture says when it arrived; minor 16

### Added
- **`lowlat_frame.arrived_us`** ([06 §3b](06-api.md), [10 §4](10-client.md), minor 16): when
  the message a picture was decoded from was taken off the network, in microseconds of
  `CLOCK_MONOTONIC`, or zero where that is not known. The session thread stamps each message
  with the pass that completed it and the stamp travels with the unit and the picture, so an
  application can time a picture from the network to its own present. Filled as far as the
  caller's `size` reaches, like the rest of the frame.
- The demo's second line gains a new picture's time from arrival to its acquire and to its
  present returning; `LOWLAT_LATENCY_TRACE` prints both per picture, with the motion sent so
  far.

### Measured
- Beside an established client on the same host, windows dragged through both and presents
  not waiting for the refresh: from arrival to the present returning, 1.32 ms at the median
  and 2.31 at the 99th percentile by planes, 0.67 and 1.37 by handle; the library's share
  outside the decode and the copy is about 40 us, and pictures with this client's own pointer
  motion in flight read the same as the rest. The few pixels a dragged window still trailed
  by in one capture in twenty are the planes route's read-back and upload; by handle this
  client's picture was seen ahead about as often as behind.

## 2026-09-24 - C5 closed: relative motion as the device reported it, a picture drawn as it arrives

### Fixed
- **A relative delta goes to the host as the device reported it** ([10 §8](10-client.md),
  [06 §3b](06-api.md)). It was scaled by the picture's size against the rectangle it was
  drawn into, so a 1920x1080 host stretched into a 2560x1440 window moved its pointer at
  three quarters of the hand, and a window dragged on a host that captures the pointer for
  the drag lagged behind it. A mouse's counts are not window pixels; motion made up from a
  device that reports positions is the application's to scale.
- **The demo draws a picture the moment it arrives** ([10 §4](10-client.md)). Its loop showed
  the picture on screen again every refresh and looked for a new one only after that present
  returned, which waits for the refresh, so a picture arriving mid-refresh reached the screen
  a refresh late: beside an established client on the same host a dragged window trailed by
  15 to 30 pixels. It now waits in acquire and presents what arrives, the picture on screen
  again only after a wait that brought nothing.

### Added
- The demo's `LOWLAT_VSYNC=0`, presenting without waiting for the refresh, and
  `LOWLAT_GFX=vk`, planes drawn through Vulkan; the second's line carries the wait from a
  picture in hand to its present and how many refreshes each picture stayed up.

### Gate
- Gate C in full passed ([impl-plan-client.md](impl-plan-client.md) C5): the desk items
  confirmed by the person at the desk against an established host, after the two fixes
  above; ten unattended minutes from a cold connect on each backend, the preferences walked
  every hundred seconds through every format that host sends -- full chroma at both depths on
  the vendor's decoder -- with no fault, nothing lost or late, and a clean leave. That host
  was silent, so those runs carried no sound. C5 is closed.
- *Later the same day*, with that host playing a looping video and its sound: ten minutes at
  each depth of full chroma handed out as a device handle, the one part of the decode half's
  gate not yet run. Each the full-chroma format throughout from one decoder build, decode
  about 0.9 ms and the device copy 0.10 ms at eight bits and 0.15 at ten, the reader at most
  one message behind, no skip, a clean leave; fifty sound packets a second decoded, none
  dropped and no resync.

## 2026-09-24 - C5: the picture's range, from the stream

### Fixed
- **A full-range picture is said to be one** ([10 §4](10-client.md), [06 §3b](06-api.md),
  minor 15). An established host sent the full range at every codec and depth, declared in its
  parameter set and true of its samples (luma 0 to 255, a fifth of them outside 16 to 235),
  and every picture was handed out as if in the video range: drawn that way it was darker, its
  blacks crushed and its contrast raised. The readers of both codecs keep the parameter set's
  range flag, where they walked past it; the software backend asks the codec library, which
  says it as a layout's full-range twin on older majors and as the decoder's range on newer
  ones, the number for it resolved by name like the pixel formats; and `lowlat_frame` gains
  `full_range`. The samples are handed out as coded, never converted.
- **`lowlat_client_acquire_frame` fills the frame as far as the caller's `size` reaches**, with
  minor 14's size the least accepted ([06 §11](06-api.md)); it refused a frame unless `size`
  covered the whole of it, which the frame's first growth would have turned into a refusal of
  every caller built against an earlier header.

### Added
- The demo hands the range to the toolkit's conversion and shows `full` in its title; the
  library logs the range when it is learned and when it changes.
- Three full-range clips, eight-bit H.264 and HEVC and ten-bit HEVC, from two independent
  encoders; the reference keeps their samples as coded.
- The readers' test checks every clip's range, and every backend's fixture run checks each
  picture's; each check was shown failing with its mechanism taken out.

### Gate
- Every committed clip, the three new ones included, decodes bit-exact with the right range on
  the open stack's two parts, the vendor's, and software through three majors of the codec
  library. Live against the established host that sends the full range: the pictures carry it
  on the open stack and the vendor's decoder, a saved picture spans luma 0 to 255, and the
  person at the desk saw the picture right through H.264, HEVC and HEVC 4:4:4 at eight and
  ten bits, every one of which that host sends when asked.

## 2026-09-23 - C10 closed: the relay, on the client

### Added
- **A relay attempt** ([03 §7](03-connectivity.md), [10 §11](10-client.md), minor 14): a relay
  and its credential in the client's configuration make the attempt relay-only. It allocates,
  permits the relay's own machine, and only then offers the relayed address and the readiness
  marker; every check, answer and record leaves through the relay, media on a channel once one
  is bound to where the host's traffic comes from. Permissions per address renewed at 240 s,
  the allocation at half its lifetime, a stale nonce adopted, nothing relayed toward loopback,
  and three typed ends: unreachable, refused, lost. A clean leave releases the allocation.
  The host takes no part.
- The relay's codec in the core, fuzzed, and the standard's long-term sample reproduced byte
  for byte; `md-5` for the key the protocol fixes, `zeroize` to clear it.
- A relay server in the simulator written from the standard, with a deployed relay's
  behaviours, and a real one in the namespace fixtures beside the host behind one forwarded
  port. The simulator's network gains a forwarded port and delivery on a shared network.
- The demo takes `LOWLAT_RELAY`, `LOWLAT_RELAY_USER` and `LOWLAT_RELAY_PASS`.

### Changed
- **A path is both directions** ([03 §5](03-connectivity.md)): a candidate that answered our
  check, and a check of the peer's that we answered, whose answer leaves before any record
  even while pacing holds it. On our answer alone the session's first records reached a peer
  still reading checks, which it dropped as malformed: every connect of this client, direct
  or relayed, showed a burst of them on an established host's log, and gate 3 failed on it.
  The namespace fixture that withholds a candidate to force the answer's source can no
  longer make a path by construction, and is judged on the probing side's check being
  answered.
- `lowlat_client_config` and `lowlat_client_status` are read and filled as far as the caller's
  `size` reaches; both were refused below their full size, which would have refused every
  caller built against an earlier header ([06 §11](06-api.md)).

### Gate
- Gates 1 and 2 ([impl-plan-client.md](impl-plan-client.md) C10): 1083 tests, the relayed
  round allocation-free both ways; nine simulated runs including sixteen minutes across three
  permission lifetimes and two nonce rotations, made through a relay that binds channels and
  one that does not, since a binding hides a permission renewed late; a real relay in
  namespaces, its host's path the relayed address and the same topology without it timing out.
- Live, a minute through the deployed relay to an established host on its machine: 27 ms of
  round trip at the median, nothing lost or late.
- Gate 3, twelve minutes through the deployed relay to the established host with motion:
  26 ms at the median against 27 for a direct session on the same pair, 688,343 fragments
  with nothing lost or late and no resend asked for -- and malformed connectivity messages on
  the host's log at connect, which failed the first run. With the path made both directions,
  a relayed session to the same host, restarted with its log cleared, showed none.
- Gate 4, this project's host with a credentialed relay beside it on its machine, twelve and
  a half minutes: the host's log naming the relayed path, nothing lost, and the relay's own
  log showing every renewal granted, its rotated nonce refused twice and the requests granted
  when sent again, and the allocation released at the leave.

## 2026-09-22 - C9 closed: a live full-chroma stream through the open stack

### Gate
- Gate 2 passed ([impl-plan-client.md](impl-plan-client.md) C9), on the discrete Intel part
  against this project's own host in its full-chroma mode, since no host at hand sends full
  chroma at its defaults: ten minutes of HEVC 4:4:4 at eight bits and 2560x1440 with motion
  -- 11,966 pictures at the rate asked for, the full-chroma format throughout, decode 1.83 ms
  at the median, never more than one message behind, no skip, no loss -- and five minutes of
  the ten-bit full-chroma layout the same way. The rate is asked for rather than taken
  because that part's link is one lane wide and the read-back is 22 ms a picture: asked for
  more, the reader falls behind by the difference, which is what [10 §4.1](10-client.md)
  says a decoder slower than its stream does.

## 2026-09-22 - Phase 11.5: the vendor backend's ten-bit read against its source, the live triple read through the boundary

### Gate
- Gate 1's vendor half ([impl-plan.md](impl-plan.md) 11.5): the ten-bit test lengthened past
  its in-flight depth, and 120 pictures of HEVC Main 10 from the vendor encoder decoded by an
  outside decoder -- 120 of 120 -- read 88.2 dB in luma at worst and bit for bit on most,
  chroma no worse than 76 dB, flat across the run. And the Vulkan backend the same way,
  through the path the host drives: nothing reads the encoder's picture back, so every
  source picture is converted a second time into a readable target and that is what is
  kept beside the stream; sixty pictures of a coloured bar over a coloured field decoded as
  Main 10 -- 60 of 60 -- read 70.5 dB on the refresh picture and bit for bit on every
  predicted one. Gate 1 is met on all three backends.
- Gate 5 met: the C# host, reading `lowlat_host_get_status` once a second, printed the
  codec, chroma and depth moving with a guest's requests -- ten-bit on, off, on and off
  again across seven encoder generations -- while the guest's decoded format followed
  between NV12 and P010. Full chroma stayed at 4:2:0 under this machine's census, as the
  degradation rule says.

## 2026-09-22 - C6: the client-only build checked on every push, two tarballs, the demo packaged

### Added
- **Each half of the library linted alone on every push**, and the client demo linked
  against the client-only library there: every other step builds all features or the
  defaults, under which a reference from one half into the other's crates compiles, and
  the demo is the one thing that links the client symbols the way an application does
  ([08 §12](08-testing.md)). The demo's Makefile takes `LOWLAT_LIB`, a directory holding
  the library to link, with a run path of `../lib` relative to the binary.
- **The build workflow produces the library in both forms**, each in a tarball named for
  what it carries, the client one with the demo inside as `bin/client` and the toolkit's
  notice beside the licence. Both builds land on the same file, so each is copied out
  before the next, and a `FEATURES` line in each tarball is written by a program that opens
  the tarball's own copy, checks its version against the header that ships beside it and
  refuses any feature bits but the expected ones. The demo names the library it loaded,
  with its version and halves, as its first line and before it asks for a peer, so a
  packaged demo can be asked what it carries and every run's log says what it ran against.
- The documentation read against the header and the code once more, and the pages that
  still described a host with a client planned brought up to date: the README's status,
  platform rows and build section, [06 §2](06-api.md) and [§13](06-api.md), the document
  maps, [10](10-client.md)'s status and thread rule.

### Fixed
- Five comments in the header's client half that a later minor had made false: an
  unavailable decoder slot's reason is in `driver`, not `name` (minor 13), the backend in
  the status is the one resolved at creation *or chosen since* (minor 11), and the fence
  on release is null because every picture was copied before it was handed out -- on the
  host for planes, on the device for a handle (minor 8) -- not because every picture is
  planes. [06 §3b](06-api.md) and [§6](06-api.md) carried two of the same.
- The client's code had never reached the CI workflow, which ran on the main branch alone.
  Its first run on a machine with no decoder found a unit test creating a client with the
  defaults, which ask for the first decoder that opens; the hermetic session's ring
  storage, leaked on purpose so its sessions can be static, counted by the leak checker
  (the blocks are kept reachable from a registry now, and the checker was shown to report
  them without it); and the three system headers the demo's toolkit compiles its sound and
  image loaders against, which the runners lack.

### Gate
- Both items passed ([impl-plan-client.md](impl-plan-client.md) C6): the build workflow's
  run produced the two libraries and the demo with the expected feature bits read from
  each tarball's own copy, and that run's client tarball, downloaded rather than rebuilt,
  streamed from an established host on macOS over the LAN for ten minutes -- 16,140
  pictures, 3.4 ms to decode and 3.1 to read back at the median, never more than one
  message behind, no loss. C6 closed, and with it the client's phases C0 to C9.

## 2026-09-22 - C9: full chroma on the open stack, the listing's labels (minor 13)

### Added
- **Full chroma through the open stack where the driver decodes into a layout the library
  reads**: the range-extension structures staged, the profile settled by the stream's own
  parameter set, the packed eight-bit and ten-bit layouts a discrete Intel part hands out
  unpacked in the read-back into the same two full-chroma formats the other backends give.
  Reported only where such a layout is offered; verified bit for bit on the four committed
  full-chroma clips on an Arc A380 ([10 §5.1](10-client.md), [09 §7a](09-compatibility.md)).
- **Every decoder row a label**, `VA-API [Intel]`, `VA-API [AMD]`, `NVDEC [NVIDIA]`,
  `libavcodec [LGPL]`, with the driver's own words in a new **`driver`** field appended to
  `lowlat_decoder_info`; the row is filled as far as the caller's size reaches
  ([06 §6](06-api.md), [§11](06-api.md)).
- The software decoder's worker count is a named rule with a test: never more workers than
  the machine has threads, and no thread of the library's raised above the application's
  ([10 §5.1](10-client.md)).

## 2026-09-22 - an Intel Arc A380 on the open stack, measured

### Measured
- Every committed clip bit-exact through the vendor's media driver on an Arc A380, ten-bit
  HEVC included; on a one-lane PCIe link the read-back is the cost -- 8 ms a picture for
  NV12 and 16 for P010 at 2560x1440 against a decode of about a millisecond -- so the reader
  keeps pace with 30 pictures a second and manages 58 of H.264 and 31 of HEVC ten-bit when
  sent more, falling behind by the difference until the receive ring is full, as
  [10 §4.1](10-client.md) says a decoder slower than its stream does; the loss the client
  then reports is the full ring's, not the wire's ([09 §7a](09-compatibility.md)).

## 2026-09-22 - the decoder table fixed, one slot a call; the open stack's messages into the log

### Fixed
- **`lowlat_enum_decoders` re-probed the whole machine on every call**: 200 ms and seven
  lines of the open stack's own chatter on standard error per index, 0.8 s for a loop over
  three rows, where the documentation said a few milliseconds. The index now names a fixed
  slot -- the open stack on each of eight render nodes, the vendor's device by ordinal, the
  codec library -- and a call probes that slot alone: 200 ms for the whole table here, the
  vendor's real decoders the bulk of it, nothing remembered between calls. A slot with
  nothing usable behind it answers with the new **`available`** bit clear (a reserved byte,
  minor 12) and the reason in its name, so a loop runs to the table's end
  ([06 §6](06-api.md), [§11](06-api.md)).
- The open stack's own messages go to this library's log per display rather than to the
  application's standard error, on both halves.

## 2026-09-21 - Phase C8 closed

### Gate
- All four items passed ([impl-plan-client.md](impl-plan-client.md) C8): every committed
  clip bit-exact through the software decoder; ten minutes each of H.264 and HEVC ten-bit
  at 2560x1440 from this host on software (1.8 and 3.0 ms a picture at the median, 31 and
  55 percent of one core, never more than one message behind) and the established host's
  defaults over the internet; the hundred-second walk over five moves against this host
  and against the established host, each move exactly one keyframe on the host's log --
  the established host's own log showing one encoder build per move and nothing else; the
  process map after a run holding the LGPL pair and nothing copyleft.

## 2026-09-21 - C8, a review and one build option: a GPL codec library by opt-in (minor 12)

### Added
- **The `gpl-libavcodec` build feature**, off by default and in no release build: the
  software decoder takes a GPL build of the machine's codec library as well as an LGPL one;
  `nonfree` stays refused. A build that opts in is its maker's combination under the GPL's
  terms and says so through **`lowlat_features`** as `LOWLAT_FEATURE_GPL_LIBAVCODEC`, the
  header being one for every build. CI tests the licence rule as shipped in a step of its
  own. With the feature on, every committed clip decodes bit-exact through the
  distribution's GPL 7.1 pair ([06 §2](06-api.md), [10 §5.1](10-client.md)).

### Fixed
- The loader asks the pair its licence before its versions, as every sentence about it
  says; an empty `LOWLAT_FFMPEG_VERSION` is unset rather than a refusal.

## 2026-09-21 - C8, second half: a decoder chosen mid-session

### Added
- **`lowlat_client_set_decoder(cl, decoder, device)`**: another decoder before a session or
  during one, probed on the caller's thread as creation probes; a kind that does not open
  answers with its stage and nothing changes. During a session it is one act -- the
  declaration re-masked and restated where it changed, the running decoder torn down, the
  new runtime opened on the decode thread, and one keyframe request made by the replacement
  once it exists -- the queue never closed, a held picture valid across it. A session of
  the handle kind refuses it; so does `LOWLAT_DECODER_NONE`
  ([06 §3b](06-api.md), [10 §5.1](10-client.md)).
- The demo moves to the next listed decoder on `Ctrl+Shift+X`, or every
  `LOWLAT_DECODER_EVERY` seconds. Against this host at 2560x1440, the open stack, the
  vendor's and software walked every ten seconds and then every hundred for five moves:
  each move exactly one reinitialisation on the host's log and the picture back within the
  second ([impl-plan-client.md](impl-plan-client.md) C8 gate 3).

## 2026-09-21 - C8, first half: the software decoder (minor 11)

### Added
- **`LOWLAT_DECODER_SOFTWARE`**: the machine's own codec library, loaded at runtime and
  only when it answers that it is an LGPL build; the pair looked for in the environment,
  the directory named at creation, beside the executable, then the linker's way, the
  highest major of 4 through 9 that opens winning; a build that answers otherwise is closed
  unused and refused with **`LOWLAT_ERR_NO_DECODER_LICENCE`**. The leading fields relied on
  are checked against the library that loaded, and every pixel format is resolved by name,
  because a 4.x pair numbers them differently ([10 §5.1](10-client.md)).
- The same four formats out of it as out of the hardware backends, converted in the
  hand-out copy: 74 to 554 us at 2560x1440 for the four. A codec counts as decoded only if
  its decoder opens. Last in the automatic order; listed last, named by version and licence
  and the directory it came from ([06 §3b](06-api.md), [§6](06-api.md)).
- Every committed clip bit-exact through an LGPL 7.1 pair, the second codec's through an
  8.x one; ten minutes from this host at 2560x1440 with motion, 120 pictures a second:
  H.264 decoded in 1.8 ms at the median at 31 percent of one core, HEVC ten-bit in 3.0 ms
  at 55 percent ([impl-plan-client.md](impl-plan-client.md) C8 gate 1, 2).

### Fixed
- The automatic decoder order with a render node named stopped after the open stack
  instead of trying the vendor's interface on the card behind that node, and the handle
  kind with a node named took any vendor device; both now do what the header's own
  sentence says ([10 §5.1](10-client.md)).

### Recorded
- A stream that reorders more than it declares loses a picture at each depth the codec
  library discovers, where the library's own readers hold it; no host compared here sends
  such a stream. The low-delay flag changed nothing on any clip and is not set.

## 2026-09-21 - C8 planned: software decode over the machine's own libavcodec, a decoder chosen mid-session

### Decided
- The deferred software-decode question ([impl-plan-client.md](impl-plan-client.md) C8,
  [10 §5.1](10-client.md)): the client decodes in software through a libavcodec the machine
  already carries, loaded at runtime and only when it answers that it is an LGPL build;
  nothing is shipped or built, and the copyleft rule of gate 4 gains that one exception as a
  mechanism -- the pair is asked before any other entry point is called and a GPL build is
  closed and refused with a status of its own. The pair is looked for in the environment,
  beside the executable, then the linker's way, the highest major of 4 through 9 winning;
  no header is pinned, the leading fields are checked against the library that loaded, and
  every number that has moved between majors is resolved by name. The same four formats
  leave it as leave the hardware backends, converted in the copy. It is last in the
  automatic order. And the application may move a session to another decoder with one
  call, one act and one keyframe; the frame kind stays the creation's. No automatic
  fallback of any kind is added.

## 2026-09-21 - Phase 14 closed

### Gate
- All four legs passed ([impl-plan.md](impl-plan.md) Phase 14): both pads through the
  launcher and a browser on this machine, with rumble and the trigger effects; both pads from
  the established client against this host; the hermetic session and the wake measured; a
  sixteen-button pad beside a report pad from one guest. Against an established host, our
  client's DualSense works whole in that host's DualSense mode and its DualShock 4 loses only
  the motion, which that host never reads ([impl-plan-client.md](impl-plan-client.md) C7).

## 2026-09-21 - demo: an Xbox pad's X and Y read back by letter; the host's own pads kept out

### Fixed
- **On the host's own machine the demo relayed the host's virtual Xbox pads back as new
  pads**, one more per pass up to the host's cap, since they are controllers to the toolkit
  like any other; a browser on that machine then evicted the real pad from its four slots.
  The demo now tells the host's pads by the location the host writes on them and never
  sends them, so a loopback run makes exactly the pads the desk has.
- **An Xbox pad's X and Y were crossed on every host.** The kernel's Xbox driver names the
  upper face buttons by letter and the PlayStation driver by position, and the letter codes
  are the position codes crossed; the toolkit reads every pad by position. The demo now
  looks up the pad's driver in sysfs and crosses the two bits back for a pad the Xbox
  driver holds. Found at Phase 14's gate with a wired third-party Xbox pad, the same on
  this host and on an established one, which placed it in the client.

## 2026-09-21 - demo: the chords on Ctrl+Shift, a keyboard grab, a fullscreen toggle

### Changed
- **The demo's chords are `Ctrl+Shift` and a letter**
  ([examples/client/README.md](../examples/client/README.md)): `I` grabs the keyboard
  through the toolkit, so the
  desktop's own keys -- the Windows key, its task switch -- go to the host while the window
  has the focus, and the bare Windows key is then sent rather than dropped; `W` toggles
  fullscreen; `D` cycles the host's output (was `Ctrl+Alt+O`); `F`, `R` and `C` as before,
  under the new modifiers.

## 2026-09-21 - 14.5: the absolute pointer is no joystick

### Changed
- **The absolute pointer declares the three primary buttons, not five, and the scan-code
  type** ([07 §4](07-platforms.md)): the kernel's joystick handler takes any device with an
  absolute axis unless it is shaped exactly as an absolute mouse, and a pointer it takes
  holds a joystick number ahead of a guest's own pads -- which a browser's vibration cannot
  reach past the fourth ([07 §4.2](07-platforms.md)). The side buttons go to the relative
  pointer whichever pointer moved last, and their releases follow them. Verified on the
  input layer: no joystick node for the pointer, the input library still calls it a pointer.

## 2026-09-21 - 14.4: the rumble road, proven byte by byte

### Added
- **Two hardware tests and a tool** for what a consumer writes to a virtual pad: a
  force-feedback effect played on the virtual pad's event node comes back as the driver's
  own report with the motors set, both products (`a_rumble_on_the_virtual_pad_comes_back_as_
  its_output_report`); a five-minute window that presents both products, keeps them alive
  with idle reports, and prints every write that reaches them (`whatever_is_written_to_the_
  virtual_pads_is_printed`); and `scripts/rumble-via-sdl.py`, which rumbles a pad through
  SDL3's HIDAPI driver, the road a game takes. The demo's pad trace prints the head of every
  report it writes back to the pad.

### Fixed
- **A set-report write keeps its own kind.** The descriptor's set-report event carries the
  report type, and every one was taken as a feature write; a writer without the output
  path would have had its output report written to the pad as a feature. A write dropped
  for its size is now logged rather than silent.

### Gate
- Leg 1 passed on this machine with the installed service, both pads, all but the trigger
  effects ([impl-plan.md](impl-plan.md) Phase 14); what the consumers themselves need is in
  [07 §4.2](07-platforms.md).

## 2026-09-20 - 14.2 and 14.3: the application as the pad sink, and the package

### Added
- **`pad_sink` in `lowlat_host_config`, `lowlat_host_poll_pad_report` and
  `lowlat_host_send_pad_report`** ([06 §3](06-api.md), [05 §7.2](05-host.md), minor 10, the
  host half): with the sink set to the application, a report pad gets no device of the
  library's own and its reports come out of a poll of their own -- the guest, the pad, the
  product, the kind, the report in the USB form -- feature reports ahead of the first input
  report, and **the pad's end after its last report** (`LOWLAT_PAD_REPORT_UNPLUG`, on the
  guest's unplug and on its leaving), which is what the application destroys its device on;
  what that device is written goes back as the output report or the feature write, and the
  guest frames it for its pad's transport. The queue is the microphone's shape: sixty-four
  reports, the oldest input report dropped and counted when nobody drains, never a feature
  report or a pad's end. **Measured through the boundary at a wired DualSense's rate**, from
  the guest thread's push to the parked poll's return: p50 13 us, p95 19 us, p99 26 us, worst
  40 us (release; 17 / 24 / 32 us in a debug build). The pad enumerations moved to the half
  both sides share.
- **The per-report path allocates nothing**, asserted (`crates/host/tests/no_alloc.rs`): the
  message read, the family rule, the report handed to the sink, queued and taken, and the
  drop at the queue's cap.
- **The package**: the service's device policy names the HID node beside the input one
  (measured: without it the node is refused under the policy and no report pad can be made),
  and a seat-access rule for the raw node of the virtual DualShock 4 or DualSense, keyed on
  the identity it shares with the real pad, for a host without the game launcher's own.

### Changed
- The seam's application-message shape carries the third argument, which a pad's report
  message names the pad in; the others leave it at zero.

## 2026-09-20 - 14.1: a pad sent as its reports is that pad, and what it is written goes back

### Added
- **The injector keeps a HID slot per report pad** ([05 §7.2](05-host.md)): a feature
  report takes the slot and is kept, the first input report creates the device from it, the
  product is fixed by that first report and a report naming another is not the pad's; the
  pad is unplugged with its slot, on the message and on the guest's end. The first message
  that can create a pad fixes its family per identifier: a state or a button makes the
  sixteen-button pad, a report naming a product makes the HID one, the sixteen-button
  messages beside a report pad are dropped, a release-all leaves a report pad alone, and an
  established peer's ten-byte touch block creates nothing.
- **What the device is written travels back whole** ([01 §11.2](01-protocol.md)): the guest
  loop polls each HID pad's descriptor every pass -- answering the driver's questions, and
  taking what an application wrote -- and sends an output report or a feature write as
  opcode 33; never the rumble message for such a pad.

### Fixed
- **The DualSense's output report is sixty-three bytes**, as the kernel's driver writes it,
  not the forty-eight a toolkit writes; the client dropped the driver's, and now takes
  either length.

## 2026-09-20 - 14.0: a controller on the HID layer

### Added
- **`lowlat_inject::uhid`** ([07 §4.2](07-platforms.md)): a DualShock 4 or a DualSense
  presented through the kernel's HID device interface with the product's own descriptor,
  identity, name and version, its location naming the guest and the pad, and a
  locally-administered address made from the guest's label and the slot, which the driver
  insists be unique on the host; the driver's calibration and firmware questions answered
  from what the peer sent or from the fixtures, the pairing answer built around the
  address; the descriptor serviced from the guest loop with no thread per pad, the device
  written only once the kernel runs it. Verified against the kernel's driver on this
  machine: both products registered with three input nodes and a raw node each, the
  driver's questions answered within its wait, the probe's own output report back, a
  second device with the same address refused as the driver promises. **Loopback on this
  machine** with the demo's raw pads and a by-hand host: both pads presented, the
  DualSense registered with the real pad's firmware version, the driver's lightbar
  reports back at the physical pads (the wireless one's framed for its transport), fifty
  thousand motion events in twelve seconds from the virtual DualSense.

### Fixed
- The DualShock 4's pairing report over USB is `0x12`, sixteen bytes (an older driver's
  `0x81` was in the fixtures and the capture script).

## 2026-09-20 - C7.2: the demo reads the Sony pads raw

### Added
- **`examples/client/pads.c`**: with `LOWLAT_PAD_RAW` set, a DualShock 4 or a DualSense is
  read from its own raw node -- found by identity once the session is up, the two feature
  reports sent first, every queued report each pass of the millisecond loop, the host's
  writes put back on the node, a motor-only report for the rumble message -- and the
  toolkit's events for the vendor's pads are dropped meanwhile; `only` drops every
  controller the toolkit reports, for a run on the host's own machine, where the pads the
  host makes from these reports are controllers to the toolkit. The second's line counts
  the reports sent and the writes applied. Smoke-run against this host: both pads found
  (one over USB, one over Bluetooth), the feature reports taken, nine hundred reports a
  second sent with none dropped.

### Fixed
- **Pad identifiers below 256** ([01 §11.1](01-protocol.md)): an established host keys the
  state, button, axis and unplug messages on the identifier's low eight bits and the report
  message on the whole of it, so the demo's raw pads, named from 0x5000, reached its
  DualShock mode as sixteen-button pads only, without touch, and their rumble came back
  under an identifier the demo did not know. The demo names them from 200; the header says
  to keep the identifier below 256.

## 2026-09-20 - C7.1: the client sends a pad's own reports

### Added
- **`lowlat_client_send_pad_report`** and **`LOWLAT_EVENT_PAD_REPORT`** ([06 §3b](06-api.md),
  [10 §8](10-client.md), minor 10): a DualShock 4's or a DualSense's input or feature report,
  as the pad delivered it, normalised to the USB form on the application's thread and sent
  raw with the standard state it implies beside it -- a DualShock 4's as its body, the touch
  block an established host reads and the state; what the host's device is written comes
  back as an event in the pad's own framing, a wireless pad's identifier, sequence and
  checksum put back. `lowlat_pad_type`, `lowlat_pad_report`, `LOWLAT_PAD_REPORT_MAX`; status
  counts the reports sent, received and dropped.
- A pad is one family until unplugged: a state for a report pad, or a report for a state
  pad, is refused at the call with `LOWLAT_ERR_INVALID_ARGUMENT`, as is a report this path
  does not carry.

### Changed
- The whole-pad message's state type is the core's; the input ring's message body grew to a
  report's size.

## 2026-09-20 - C7.0: the pad report framing in the core

### Added
- **`lowlat_core::pad`** ([01 §11.1](01-protocol.md), §11.2): the two products and their
  identifiers; the input, output and feature report shapes in the USB form; the standard
  state a report implies (the toolkit's own numbers: sticks exact over the signed range,
  the vertical ones away-from-the-player positive, the hat as direction bits); the
  wireless framings normalised on the way in and put back on the way out, under the
  checksum the pads use; the touch block an established host's DualShock mode reads; the
  inbound and outbound message framing, with the DualShock 4's body travelling without its
  identifier byte. Opcodes 31 and 33 named in the control vocabulary.
- **Fixtures from the pads on the desk** (`crates/core/tests/data/pad/`, captured by
  `scripts/capture-pad-fixtures.py`, addresses zeroed): the descriptors, the calibration
  and firmware reports, the pairing report's shape, an input report at rest and one held
  (a finger on the touchpad, Cross down) for each, and **both pads over Bluetooth**: the
  wireless inputs verify and normalise; the DualSense's wireless calibration and firmware
  answers are, checksums stripped, byte for byte its USB ones, which ties the seeds and the
  offsets to the device; the DualShock 4's wireless calibration answer groups its gyro
  ranges where the USB one interleaves them, and is reordered for the driver as it is
  re-identified. The reads are tested against them and the framing round-trips over ten
  thousand random reports.

### Changed
- The injector's whole-pad button bits are the core's, re-exported, so the raw report is
  read into the same set the two established messages use.

## 2026-09-20 - Phase 14 and C7 planned

### Decided
- **The DualShock 4 and DualSense pair rides the pair of opcodes that exist for it**, 31 in
  and 33 out, raw reports in the USB form, the product named in an argument no established
  host reads ([01 §11](01-protocol.md)). Not a new message and not the device passthrough.
- **The peer chooses the family, per pad, by the first message that can create it**; the
  host presents the product on the HID layer through `uhid`, answers the driver from the
  peer's feature reports with defaults for the rest, makes the pad's address itself, and
  sends back what the device is written whole ([05 §7.2](05-host.md), [07 §4.2](07-platforms.md),
  [00 D12](00-overview.md) amended).
- **An application may own the device instead** (`pad_sink`, a poll of its own on the
  microphone's wake; [06 §3](06-api.md)); the daemon keeps the library's device.
- **The client library derives the standard state beside the report**, normalises Bluetooth,
  sends feature reports first, and hands back the host's output reports as an event; the
  demo reads the raw nodes itself, and reports go to this library's hosts by default
  ([10 §8](10-client.md), [06 §3b](06-api.md), minor 10 planned).
- Order: C5's desk items, then C7 (the client half, gated against an established host's
  DualShock mode), then Phase 14, then C6.

## 2026-09-19 - Phase C5's second half built

### Added
- **The pointer decoded** ([10 §7](10-client.md), [06 §3b](06-api.md), minor 9):
  `LOWLAT_EVENT_CURSOR` with the picture as RGBA from a buffer the handle owns, valid until
  the next poll, the hotspot in its pixels, the suppressed flag and the position in window
  units; the cache the initialization declares, kept by checksum and emptied on the host's
  forget bit; a name not held delivers the rest; a picture already delivered travels as its
  checksum alone. The reader takes 8-bit RGB and RGBA up to 512 square and is fuzzed.
- **Rumble** (`LOWLAT_EVENT_RUMBLE`) and **the guest list** (`LOWLAT_EVENT_GUEST_LIST`, the
  body through the caller's buffer with the recipient's number; `number` in status).
- **The client's metrics** (`lowlat_client_get_metrics`, [10 §9](10-client.md)): per
  channel the fragments arrived, arrived late, duplicates, out-of-window drops, negatives
  sent, bytes, messages and a recent-loss figure over about thirty seconds; the round trip
  and the connected time.
- The demo draws the pointer at the picture's ratio, rumbles the pad named, reads the guest
  list with its toolkit and puts the host's figures for this guest beside its own.

### Changed
- The receive ring counts what it accepted and what arrived behind a later fragment; the
  session counts the negatives it sent per channel ([01 §9](01-protocol.md) unchanged on the
  wire).

### Fixed
- **The demo's sticks were upside down on an established host**: the toolkit already hands
  a stick over with away-from-the-player positive, the wire's convention, and the demo
  negated it again on a trace read backwards at C3. The values pass through now.

## 2026-09-19 - Phase C5's second half planned

### Decided
- The pointer's picture is decoded in the library and delivered from a buffer the handle
  owns, valid until the next poll; the cache the initialization declares is kept by
  checksum; scaling the pointer is the application's, by the ratio of its rectangle to the
  picture ([10 §7](10-client.md), [06 §3b](06-api.md), minor 9 planned).
- The guest list is handed to the application with the recipient's own number, unread by
  the library; the number goes into status ([10 §7](10-client.md)).
- The client's metrics take a shape of their own -- arrivals, late arrivals, duplicates,
  out-of-window drops, negatives sent, bytes, messages, and a recent-loss figure over about
  thirty seconds, per channel -- and the host's structure stays the host's, reaching the
  client's application through the guest list ([10 §9](10-client.md)).
- Rumble is an event with the pad and two eight-bit motors ([10 §7](10-client.md)).

### Corrected
- [01 §11.2](01-protocol.md): a cached pointer name that carries no size means the size and
  hotspot sent with the picture.

## 2026-09-19 - Two faults the gate found, fixed

### Fixed
- **The host lost its encoder after ten to twenty pipeline builds** and ended every guest
  with the encoder's status until restarted: each build loaded and unloaded the vendor
  runtimes and the graphics loader, and the C library's static thread-local area, given back
  only in stack order, ran out ([07 §8](07-platforms.md)). Runtime libraries now stay loaded
  for the process's life and the process keeps one graphics instance. The full-chroma census
  refusal is logged once per census rather than once per frame.
- **The demo's picture froze after a switch to ten bits**: the toolkit's renderer keyed a
  texture's recreation on the upload format, which the eight and sixteen bit layouts share,
  so the sixteen-bit uploads went into an eight-bit texture and changed nothing
  (`third_party/matoya/PROVENANCE.md`). The demo now prints the toolkit's own lines.

## 2026-09-19 - Phase C5, the decode half built

### Added
- **The client reports its decode times** ([10 §7](10-client.md), [01 §11.4a](01-protocol.md)):
  both kinds on a two-second clock, the smoothed figure of decode and hand-over per picture
  and of the sound decode; the round-trip figure in status is live against a host that sends
  nothing else to acknowledge.
- **Full chroma in the HEVC reader** ([10 §5.1](10-client.md)): the range-extensions profile
  at 4:2:0 and 4:4:4, both extension syntaxes; two planar formats, `LOWLAT_FORMAT_YUV444` and
  `LOWLAT_FORMAT_YUV444_16` ([06 §3b](06-api.md)).
- **The preferences** ([06 §3b](06-api.md), minor 8): `lowlat_client_config.video` with the
  size request and the three colour preferences, masked by what the decoder takes;
  `lowlat_client_set_video_config` mid-session; status says what was asked, declared and
  decoded.
- **The vendor decoder** ([10 §5.1](10-client.md), [09 §7a](09-compatibility.md)): driven from
  the library's own readers, probed at creation by building a decoder per combination, every
  clip bit for bit including full chroma; `LOWLAT_DECODER_VENDOR` accepted.
- **The handle path** ([10 §4](10-client.md), [06 §3b](06-api.md)): `LOWLAT_FRAME_HANDLE` on
  the vendor decoder hands out an opaque descriptor with per-plane offsets and an allocation
  number; the read-back becomes a 0.09 ms device copy at 2560x1440.
- **The decoders listed** ([06 §6](06-api.md)): `lowlat_enum_decoders` with one row per
  backend and device, what it decodes, its limits and whether it exports a handle.
- The application toolkit the demo draws with is a vendored tree with a provenance note; its
  GL renderer imports the descriptor and fills its textures on the device.

### Gated
- Ten-minute runs against this host on both backends and by both routes with the
  preferences walked mid-session, and against an established host over the internet: the
  reader never more than one message behind, every switch answered within the second
  ([10 §4.1](10-client.md), [impl-plan-client.md](impl-plan-client.md) C5). Real full
  chroma stays unstreamed: this host's service refuses it by census and twice answered a
  ten-bit reconfigure with an encoder fault that outlived the session, a host-side item.

## 2026-09-19 - Phase C5 planned, the decode half first

### Decided
- The video declaration is a preference masked by capability, grouped as
  `lowlat_client_config.video`, with no fallback to another decoder ([10 §5.1](10-client.md),
  §7; [06 §3b](06-api.md), minor 8 planned).
- The second backend is driven from the library's own readers and probed at creation by
  building a real decoder per combination ([10 §5.1](10-client.md)).
- The handle path is in this phase on Linux: exportable device slots sized at the stream's
  size, one device copy, an opaque descriptor as the first handle kind ([10 §4](10-client.md)).
- The three deferred decisions of 2026-09-16 are decided as none in v1; the reader's lag in
  status is the application's warning ([10 §4.1](10-client.md)).
- Opcode 21 goes out on a two-second clock with both kinds ([10 §7](10-client.md),
  [01 §11.4a](01-protocol.md)).

### Corrected
- [01 §11.5](01-protocol.md): both colour bits are preferences a host degrades on, as
  [05 §6.1](05-host.md) has said since 2026-09-01; the paragraph still said 4:4:4 was refused.

## 2026-09-18 - Phase C4: sound

### Added
- **`lowlat_client_acquire_audio`** ([06 §3b](06-api.md), [10 §6](10-client.md), minor 7):
  one packet a call, signed sixteen-bit stereo at 48 kHz, in the order the host sent them,
  decoded on the caller's thread into the caller's buffer -- the uncompressed form passed
  through, the compressed one decoded through the same contained decoder the host reads a
  microphone with, generalised over channels. The receive loop stamps each packet and parks
  it in a pool of 32; a full pool drops the newest and counts it. There is no playback window
  in the library: the application's device has the clock and its buffer is the window, so the
  library orders and decodes and the device paces. Status gains the packets decoded, dropped,
  refused and queued, the last packet's age between the wire and the call, and the codec.
- **The demo plays sound** through the toolkit's device from a listening thread, at the
  window a desktop client runs (75 ms to 150); a resync is read from the device's own queue
  and logged as it happens; the second's line carries the sound figures; `LOWLAT_AUDIO_TRACE`
  prints every packet and `LOWLAT_RAW_AUDIO` asks the host for uncompressed.

### Changed
- The sound decoder moved from the microphone's module to `lowlat-audio`'s `decode`, taking
  its channel count and capacity; the fuzz target feeds a stereo decoder beside the mono one,
  with the harness's own panic hook silenced -- it aborted before unwinding, so a contained
  panic read as a crash and the target had never run.

### Verified
- The hermetic session carries a real tone in both codecs under the three network scripts:
  every packet handed over, uncompressed sound equal sample for sample, compressed sound at
  each channel's level ([impl-plan-client.md](impl-plan-client.md) C4). Against an
  established host on the second machine, eighty-five minutes with sound playing there: a
  quarter of a million packets, none dropped or refused, the packet's age at hand-over 0 to
  1 ms, the device's queue drifting at 40 ppm and flushing every 35 minutes -- at most one
  resync in any thirty. From this host, thirty minutes with nothing dropped or refused and one
  resync, on a device that was a null sink so the host would not re-capture the demo -- which
  measures the sink's timer, not drift.

## 2026-09-18 - Phase C3: input

### Added
- **`lowlat_client_set_viewport` and the `lowlat_client_send_*` calls**, one per kind ([06 §3b](06-api.md),
  [10 §8](10-client.md), minor 6). The application says where it drew the picture, in the
  units its positions use, and reports what happened in its window; the library maps
  positions into the picture's own pixels on the session thread, where the stream's size is
  known -- the far edge bumped, the clamp, the extents swapped for a quarter turn, relative
  deltas scaled by the picture against the rectangle -- and applies the rules every client
  applies: a press outside the picture dropped and its release sent, a key of code zero
  dropped, an unchanged pad state not repeated, release-all on the application's word. No
  fit is computed and no display scale factor enters. Reports cross a fixed ring from the
  handle to the loop, dropped and counted when it is full, never blocking the caller.
- **The relative-mode event** (`LOWLAT_EVENT_RELATIVE`): the pointer message read for its
  two mode bits, the event raised on the transition alone with the position to warp to on
  the way out, put back through the same rectangle.
- **The demo drives a host**: keyboard, mouse and both attached pads from the toolkit, the
  key table generated from the toolkit's own map crossed with the kernel's usage table,
  presenting on a thread of its own so the event loop runs at the toolkit's cadence, chords
  for the fit, for letting go of a captured pointer, and for cycling the streamed output
  through the application protocol.

### Verified
- Against an established host with two monitors over the wide area: typing, aiming on both
  outputs switched from the demo, aiming stretched and at the picture's own size, a drag out
  of the window, both pads in a game, mouselook in and out; against this host, a minute of
  scripted input with the two ends' counts agreeing by kind and the census naming every
  opcode an established client sends and no other ([impl-plan-client.md](impl-plan-client.md)
  C3). The hermetic session runs this host's own input expansion over what the client sends.

## 2026-09-17 - Phase C2: a picture from a real host

### Added
- **`lowlat-decode`: the library reads the bitstream itself, the device decodes it**
  ([10 §5.1](10-client.md), [impl-plan-client.md](impl-plan-client.md) C2). The device
  interfaces on this platform decode a picture from its parameters and slices, so the
  parameter sets, slice headers, picture order, reference lists and the decoded picture
  buffer are the library's: H.264 in full syntax (fields and MBAFF, B slices, reference-list
  modification, weighted prediction, the marking process with long-term references, gaps
  in the frame count) and HEVC (short- and long-term reference sets, dependent slices,
  tiles and wavefront entry points, leading pictures dropped after a stream-starting random
  access point), eight and ten bit, scaling lists from the sets or the defaults. The VA-API
  backend beneath: one configuration and context, a fixed pool of surfaces the picture
  buffer indexes, every parameter staged in storage allocated once, the picture read back
  through the surface's own mapping. Nothing is allocated per unit; a unit that needs more
  than the fixed arrays hold is refused, never truncated. A stream that declares nothing
  about its reordering is held back only as far as it proves it must.
- **Eighteen committed clips with an independent decoder's checksums** ([08 §10](08-testing.md)):
  three from this host's synthetic source at 720p and fifteen from two other encoders at
  128 and 256 square -- B pyramids, MBAFF, CAVLC, slices, scaling lists, ten bit -- every one
  decoding bit-exact on the device. Both readers are fuzzed; the two crash inputs the first
  minutes found are regression tests.
- **`lowlat-drivers`**: the device interfaces reached at runtime -- the generated bindings,
  the loaders, the display and the device context -- in one crate shared by the encoders
  and the decoder, so a client-only build carries neither pipeline.
- **The frame queue and the decode thread** ([10 §4](10-client.md), [10 §10](10-client.md)):
  a latest-wins ring of four slots, model checked, the producer stealing the oldest ready
  slot and never a held one; the slots sized at the configuration's ceiling, backed on the
  decode thread at the first picture, demand-zero, each picture laid out at its own pitch;
  the decode thread taking units from the receive thread's pool, running the C1 policy
  over the real backend and carrying the one keyframe request to the session thread. The
  decoder is opened at creation, so a machine without one is refused there with the stage
  named; a client with nowhere to draw may ask for none.
- **The pictures at the boundary, minor 5** ([06 §3b](06-api.md)): `lowlat_client_acquire_frame`
  outside the handle's lock, `lowlat_client_release_frame` with a none-only fence, the
  frame, plane and fence types, the decoder and frame-kind choices at creation, the ceiling
  and the device, the decoder's state and its times in status, the decoder statuses and
  the decoder-failed outcome.
- **`examples/client`**: the C demo on the application toolkit -- one file for signaling,
  one for the session and the window; a line of figures a second and the same in the title
  bar; three knobs for measuring (the rate asked of the host, a presentation cap, a timed
  leave).
- The hermetic session decodes: 477 pictures through this host's own framing to the real
  decoder, frame for frame the reference decoder's, with the keyframes announced and with
  them not; a decoder at half the stream's rate records its lag.

### Measured
- On this machine's open-stack decoder, 1080p H.264 at 120 pictures a second: decode 2.0 ms
  a picture at the median and 2.3 at the ninety-fifth percentile, read-back 2.0 and 2.2,
  the queue at one, the reader at most one message behind, 208 MB resident (63 at
  creation; the slots are 12 MB of it, the rest the two drivers' code and buffers). Ten
  minutes against this host with one decoder build and no keyframe request; ten minutes
  against an established host on another machine with a clean departure on both logs and
  no copyleft library in the process map. The cadence at the three rate ratios and the
  half-rate lag are in [10 §4.1](10-client.md) and [10 §5](10-client.md).
- The read-back copy: the driver's own mapping of the surface is most of the 2 ms, the
  copy out of it a quarter of a millisecond; a streaming-load copy makes the copy four
  times faster and the live figure six percent better, and was not taken.
- An established host requires the offer's `mode` ([04 §4](04-signaling.md)).

## 2026-09-17 - Phase C1: the client core, and a hermetic session

### Added
- **`lowlat-client`, the connecting side of the protocol below the media**
  ([10](10-client.md), [impl-plan-client.md](impl-plan-client.md) C1). The seam mirrored: the
  offer's credentials out, the answer's in, one socket, the session keyed from the host's
  block under either cipher, with a setting that asks for the legacy one. The session logic
  is a sans-IO driver the shell thread runs one pass at a time: the start-up sequence (the
  fourteen-key initialization, the diagnostics message, a declaration for each secondary
  stream and none for the first), the control vocabulary of [10 §7](10-client.md) as events,
  access units off the video channel into a pool for the decoder's thread, sound packets
  counted, a clean departure as a zero disconnect, and the reader's lag as a number.
- **The keyframe-aligned catch-up over arrived messages**, on the receive thread: when the
  reader is more than one message behind, keyframe metadata ahead whose picture has arrived
  is skipped to and the pictures before it are discarded and counted. Nothing is skipped over
  a gap and nothing is skipped when no keyframe is ahead; both have named tests. The core's
  receive ring can now count, peek at and skip the complete messages ahead of the reader.
- **The decode policy as a state machine over a decoder interface** ([10 §5](10-client.md)),
  with only a test fake behind it until the first backend: a decoder is built from the
  stream, every parameter-set-led unit rebuilds it unless the announced bit is set, a stale
  generation and a rebuild bit tear it down, a fault destroys it and asks the host for a
  keyframe exactly once, a decoder waiting for a keyframe asks for nothing, a format change
  rebuilds and re-feeds the unit once, and a backend that cannot be built ends the stream.
  Each rule has a named test and each was broken once to see it fail.
- **The client half of the C ABI**, minor 4 ([06 §3b](06-api.md)): `lowlat_client` with
  create, destroy, the four-call seam, status, user data out and the event poll; the seam's
  types shared by both halves; the header compiles alone with either half hidden.
- **A hermetic session under the simulator**: this host's own framing and negotiation
  against the client's driver, at zero loss, one percent loss and five milliseconds of
  reorder, thirty simulated seconds each and three hundred for the lossy two, every access
  unit whole and in order with keyframes where the host said, the census agreeing opcode for
  opcode in both directions. And the real threads against this host's own admission over
  loopback, under both ciphers.
- The connecting side writes the initialization; a body with a real client's values comes
  out the length that client sent.

### Changed
- The frame pool and the event queue moved from the host crate to the common one, where
  both halves reach them; the pool's keyframe flag became a tag word, the queue took the
  seam's event type, and the pool's model check now runs in CI.

### Corrected
- [10 §3](10-client.md): the access-unit buffer is sized from the ring, not at 16 MiB. A
  message has to sit entirely in the receive ring before it can be taken, and the ring
  refuses a fragment further than its depth past the reader, so nothing larger than the
  ring's depth times a fragment's body -- about 4.8 MB -- can ever complete, on this ring or
  on an established client's. The 16 MiB that client allocates is room nothing fills.
- [10 §10](10-client.md): the receive thread owns the ring and hands access units to the
  decode thread; the decode thread does not drain the ring. The catch-up therefore runs on
  the receive side, and it runs whether or not the decoder keeps up, which bounds a stalled
  reader's backlog at one keyframe interval.

## 2026-09-16 - The video protocol, read from both ends and sent to a guest that reads it

### Changed
- **A guest that declared the video protocol is sent a keyframe-metadata message before every
  keyframe, and the keyframe carries the announced bit** ([05 §6.1a](05-host.md),
  [01 §11.3](01-protocol.md)). Per guest, from the initialization's `_VideoProtocolVersion`,
  and never over the browser pipe, which carries no video header; a guest that did not declare
  it is sent the older framing exactly. The rebuilt bit is a latch per guest cleared by the
  first keyframe that reaches the peer, so a refused keyframe does not spend it. Without the
  pair every keyframe is a decoder rebuild on the current client generation, since parameter
  sets are repeated on every one.
- The video header's byte 8 carries the codec, and a guest seated on a running stream is
  described by what the stream codes rather than by the admission defaults: a guest joining
  after another moved the stream to ten bits was told eight, in the one field a decoder is
  built from before any bitstream is parsed.

### Corrected
- [01 §11.3](01-protocol.md), [§11.5](01-protocol.md): `_VideoProtocolVersion` carries the
  literal `1` and a host tests it for nonzero, nothing finer; the established host applies it
  room-wide and rebuilds its encoder when the room's answer flips, while a host writing the
  header per guest may decide per guest. What the declaration switches on, all of it or none:
  a 21-byte metadata message before every keyframe (its layout is now written down), whose
  rebuild bit replaces the parameter-set rule on the client; bit 5 on every keyframe and no
  other picture; and the host's configured keyframe interval, ignored otherwise. Bit 5 alone
  is safe but is nobody's protocol. `resolutions` is the size request per stream, its first
  entry taking precedence over `resolutionX` and `resolutionY`, not a list of what the client
  can display.
- [01 §11.3](01-protocol.md): byte 8 of the video header is the codec, `1` H.264 and `2` HEVC,
  which older hosts wrote as a constant `1`; bit 4 is the lock state of the host's session,
  not full screen.
- [10 §5](10-client.md), [impl-plan-client.md](impl-plan-client.md) C2: the decoder is also
  torn down by a metadata message's rebuild bit, and bit 5 exempts a picture from the
  generation rule.
- [10 §5](10-client.md), [§7](10-client.md), [impl-plan-client.md](impl-plan-client.md) C1:
  a client's keyframe request is one act with its decoder teardown and there is at most one
  per fault, because a decoder that has no picture to fault on asks for nothing; the earlier
  "ask on the first fault, rebuild when faults persist" would have asked per bad unit, which
  on the established host is an encoder rebuild each. At start a client declares stream 0
  through the initialization and sends opcode 13 for the two secondary streams only, waiting
  on no acknowledgement; the first keyframe is the host's to send.
- [10 §4.1](10-client.md), [§5](10-client.md), [§9](10-client.md), the client plan: what
  latest-wins costs (uneven motion under a rate mismatch, never accumulated delay) and what
  it cannot do (thin an undecoded backlog), with four decisions deferred to the numbers C2
  records -- a decode-lag keyframe request, a presentation-rate hint with a sustainability
  event relayed by the application as `encoderFPS`, a pacer in the application, and temporal
  layering on the host as the only per-guest frame-rate lever.

## 2026-09-15 - The client, designed

The client half is planned: [10-client.md](10-client.md) is the design,
[impl-plan-client.md](impl-plan-client.md) the phases C0 to C6, [06 §3b](06-api.md) the
surface, [00 D14](00-overview.md) the decision. Decided at the interview: acquire and release
for pictures with a fence, at most two held; VA-API then NVDEC, no Vulkan Video decode,
software decode deferred with its licence question; the library decodes sound and encodes
input, the application owns the device and the window; signaling in the example, not the
library; one stream over the native transport on Linux. The gate is an established host,
passed again at every phase so that what ships is always a client that connects.

### Corrected
- [01 §11.3](01-protocol.md): video header bits 5 and 6 -- parameter sets that need no
  decoder rebuild, and the keyframe-metadata message a lagging client looks ahead for and
  skips to. Neither is emitted by this host yet; the first is the cheapest improvement it owes
  a newer client, since it and the established host both repeat parameter sets on every
  keyframe and every such keyframe is a decoder rebuild without it.
- [01 §11.5](01-protocol.md): the fourteen-key initialization the current client generation
  sends, in order, with what each key means; a client of ours sends it.

## 2026-09-15 - The C ABI in its own crate, in two halves

The first step of the client SDK, taken before the first pre-release so that the header it
ships is the one that lasts ([06 §2](06-api.md), [§11](06-api.md)).

### Changed
- **`lowlat-sdk` builds the shared object and the header; `lowlat-host` is the host
  orchestration beneath it.** The generator now reads a crate that holds nothing but the
  boundary, which is what lets a feature on a module become a guard in the header without a
  file being named.
- **Two features, `host` and `client`, each a half of the library.** A build without the
  host compiles none of the display stack, so a platform that can only be a client can build
  the library at all. The header declares both halves unless the application defines
  `LOWLAT_NO_HOST` or `LOWLAT_NO_CLIENT`, and then a call into the missing half fails to
  compile rather than to link. The client half is empty for now; the seam exists.
- **The handle is `lowlat_host`**, made by `lowlat_host_create` and freed by
  `lowlat_host_destroy`, so that a client handle can be a second type and a host call on it
  does not compile. The one-handle-two-roles shape of the established SDK is what this
  refuses. Minor 3.

### Added
- `lowlat_features()`: which halves the loaded library carries, as two bits, so a loader
  learns it once rather than at whichever name it failed to resolve first.
- The gate's harness asks it first. A build of one half leaves an object of the same name in
  the same place, and the gate ran against one once.

## 2026-09-12 - The browser transport, begun

Phase 13 opens ([impl-plan.md](impl-plan.md)): a browser as a guest over SCTP on DTLS 1.2, on
the same attempt socket, chosen by one field in the offer. The decisions are in
[00 D3 and D13](00-overview.md); this entry grows as the sub-phases land.

### Added
- **The process certificate** (`lowlat-crypto`): a P-256 key pair in a self-signed
  certificate with no extensions, minted once per process from the crate's own entropy, and
  its SHA-256 digest in the form the credential exchange carries -- the hash name, a space,
  and uppercase pairs joined by colons. A peer trusts it by that digest and nothing else, so
  the certificate is a container for a key and carries nothing a peer might refuse.
- **The username fragment is drawn from six bytes rather than four**, so its encoding is
  eight characters with no padding; `=` is not a character the credential grammar admits,
  and a browser that checks would refuse it.
- **The media seam.** The guest loop reads a fixed set of calls from its session -- feed a
  record, poll, the next deadline, drain, queue a message, take one, liveness, pressure and
  the round-trip figures -- and that set is now a trait in the core, implemented by the
  native session by delegation. The endpoint and the shell take the media half as a type
  parameter with the native session as the default, so everything that exists keeps its
  shape and the browser session is a second instantiation of the same loop rather than a
  second loop. A media half may also report a **fault** -- a handshake that did not complete,
  an association the peer ended with an error -- which the native session never does.
- **Owed answers, in every state.** The connectivity engine keeps sixteen answers pending
  rather than four, because a peer running a full agent checks every pair it holds in one
  burst, and it arms its timer for an owed answer after the path is chosen as well as
  before, because such a peer keeps checking the path it uses and reads an unanswered check
  as the path gone.
- **The browser session** (`lowlat-net`, `web`): a DTLS 1.2 record layer and an SCTP
  association behind the media seam, both sans-IO crates fed bytes and told the time by the
  shell, both timed from the session's own clock -- the record layer's instants are derived
  from the millisecond clock against one epoch, the association's timeline from the moment it
  was opened -- so a browser session runs under the same fake clock as a native one. The host
  is the DTLS client and fires the first flight the moment the path exists; the association
  begins once the peer's certificate matches the digest the credential exchange carried, and
  a certificate that does not, or a handshake that never completes, is a **fault** rather
  than a silence. The mapping is the browser client's and is applied in one place: the
  control header kept, the video and audio headers dropped, one association message per
  protocol message, the binary identifier only, every stream reliable and ordered. What the
  congestion controller reads -- the window, the stale count, the byte and packet counters
  -- is synthesised from the messages queued and in flight and the association's own
  figures, so the controller and the gate steer this pipe unchanged. Records the layer
  produces while input is fed are staged for the next output pass; a message a reader has
  not taken is held, a thousand deep per channel, and the oldest goes beyond that.
- The dependency policy gained one ignored advisory, with its reason: the time crate the
  record layer formats a validity with, whose fix wants a newer compiler than the workspace
  minimum. The minimum is to be raised on its own rather than inside this phase.
- **A server link is made at once, a client link on the path.** The peer's first flight can
  land before this side's own punch has settled, and a link that did not exist yet dropped
  it and cost the peer a whole retransmission interval: over loopback the pipe was secure
  976 ms after the path and is now secure 18 ms after it. A client link still waits for
  the path, because it fires its first flight the moment it exists and its retries would
  run out while the punch was still finding one.
- **What the pipe carries on a lossy path is bounded the way any fair stream is.** The
  association answers every loss and every reordering by halving its window and then
  growing it one packet per round trip, so a 600 KiB picture and eight deltas that cross
  a clean 20 ms link in about half a second take seven seconds at one percent loss, and
  five milliseconds of per-datagram jitter alone -- neighbours reordered constantly, every
  reordering a reported gap -- took six. About 1.2 packets per round trip over the square
  root of the loss rate: two megabits at this path's 60 ms and one percent. The native
  transport sends at the rate the host chooses and repairs the gaps; this pipe cannot, and
  the rate controller follows it down. A lower retransmission floor was tried and moved
  the figure by five percent, so the defaults stand.
- **The pipe is chosen by the offer and reaches the C ABI** (`lowlat-kessel`, `lowlat-host`,
  `lowlatd`). The offer's `mode` and the peer's certificate digest are read; a browser attempt
  without a digest, or with one that is not a SHA-256 digest, is refused at registration with
  its own status, because there would be nothing its handshake could be checked against; on a
  browser attempt the answer carries the process certificate's digest with its hash name and
  no media key. `lowlat_attempt_info` gains `transport` and `fingerprint`, **appended and
  size-gated**: the boundary reads the structure field by field within the caller's `size`
  and never through a reference to the whole of it, so an application built against minor 1
  registers a native attempt as it always did, whatever lies past its allocation. Minor 2,
  with `lowlat_transport`, `LOWLAT_ERR_FINGERPRINT` and `LOWLAT_OUTCOME_HANDSHAKE_FAILED`.
  The guest loop is written once against the media seam and built for whichever pipe the
  offer asked for; the helpers it calls take the seam and not the native session.
- The daemon carries the two state machines' own log lines onto its stream at the level they
  chose, so a handshake that fails is one log and not two.
- **A failed pipe is its own ending.** The guest loop asks its media half for a fault on every
  pass and ends the attempt with `HandshakeFailed` before liveness can call it a peer gone: a
  path existed and the pipe on it did not.
- **The encode-latency report is on the clock**: every two seconds from the moment the path
  exists, on every transport, zero until a picture has been timed, instead of every thirtieth
  frame. A count is a cadence only while frames flow; a still desktop sends one frame a second,
  and a browser page reads five seconds of silence on the control channel as a dead link.
- **A declaration without the base bit counts.** Every native declaration carries it and a
  browser's carries only the codec bit, so a browser declaring the base codec declared zero,
  which the consensus reads as no declaration at all; the bit is put in on both the
  initialisation and the encoder configuration.
- **Two fuzz targets for the pipe.** The record layer is fed arbitrary datagrams in every
  state it passes through, with a real peer advanced between them so the deeper states are
  reachable at all; the association is fed arbitrary bytes carried as real application data
  by the far side's record layer, so its parser sees them exactly as it would from a hostile
  browser. Both run seeded. Thirty and forty seconds clean at about fifty executions a
  second, which is what a handshake's signatures cost under the sanitizer; the minimized
  corpora are committed.
- **Live gate 1, a stock browser client on Chrome, on the first connect** (2026-09-12,
  17:05): the offer took the pipe, the path came up over the LAN, the handshake completed,
  the association came up through an INIT collision (the browser begins it too), the
  browser declared itself, and the stream ran at 120 fps on a still desktop with 5 to 7 ms
  of round trip, no retransmissions, and input landing. Two things it found:
  - **The sequence set said nothing about its reorder depth**, and the browser's hardware
    decoder on one platform held pictures back to the level's worst case: **a hundred
    milliseconds** of decode on a stream with no reordering in it. Both H.264 writers now
    carry the bitstream restriction with `max_num_reorder_frames` zero, traced on the vendor
    stream before and after; **ten milliseconds** on the second connect, against two on the
    same machine's native client. Every macOS decoder of this stream, native or browser, had
    been paying this.
  - The two state machines' packet dumps reached the journal at hundreds of lines a second;
    below a warning they are debug now, and formatted only when asked for.
  Then the soak: sixteen minutes at 50 Mbps with sound and input, 94738 frames and 47638
  sound packets carried, no retransmission on the LAN, round trip 4 to 18 ms, and the
  browser's departure read as a clean leave rather than a silence. The association's
  library warns once per connect that a cookie acknowledgement arrived in a state it did
  not expect, which is the collision -- both ends begin the association -- resolving; benign.
- **Measured, in release, ten seconds of a stream shaped like a real one** -- sixty 30 KiB
  pictures and fifty sound packets a second, 14.7 Mbps -- through a pair of sessions under
  a fake clock: **23 allocations per datagram on the host side and 20 on the guest's**,
  about 350 and 300 per message; **14 us per datagram at p50 on either side, 15 at p95,
  24 at p99**. At that rate the pipe alone is about two percent of a core per browser
  guest, against a native path that allocates nothing. Accepted, and now a number.
- **`examples/web-client`, and live gate 2 on two browser families** (2026-09-13). The
  smallest page that streams from the service: the signaling client in the peer role, a peer
  connection with the three pre-agreed channels and a synthesized answer in the current
  data-channel form, the declaration on channel 0, and the picture decoded by the browser's
  own decoder and drawn as a WebGL2 quad, all on the main thread. Keyframes are read off the
  bitstream's unit types rather than replayed from a cache; a decoder that needs a fresh
  chain asks with opcode 13. The rate and frame rate fields go out as the application's
  video configuration once the first picture has arrived, because a request that arrives
  before the stream exists is dropped as a change to nothing. Both Chrome and Firefox
  connected on the first try -- 340 ms from offer to association, Firefox over the host's
  IPv6 candidate -- and were driven through their developer-tools protocols rather than
  clicked; then both sat eleven minutes side by side at 60 fps, 41293 and 40445 frames decoded with no decoder error and no retransmission, and both departures -- a button on one, the tab closed on the other -- read on the host as a clean leave. The 43 distinct connectivity checks the two browsers sent
  during their connects went through the check parser's corpus, which keeps the seven that
  reach branches nothing else did. Two things the page's own rate
  field made visible and which stay open: the keyframe an encoder rebuild produces is 20 to
  26 KB whatever the rate, so the keyframe-over-262144-bytes item is still unverified against
  a browser; and on loopback with no loss the stale count holds the rate at picture size
  times frame rate ([05 §5](05-host.md)).

### Fixed
- **The Vulkan Video H.264 set now carries its usability information** (2026-09-13). It was
  the one writer with none: no bitstream restriction, so a decoder that cannot know the
  reorder depth holds pictures back to the level's worst case, and no colour description, so
  a decoder is entitled to guess the matrix. It now states a reorder depth of zero, a
  buffering of one, and BT.709 throughout, like the other two; traced on the device's own
  stream before and after, and decoded by an independent decoder as BT.709 with every frame
  read. The seat dump that produced the trace can now reach the third encoder, which it could
  not: it named the open backend, and the third is chosen only over an unnamed one on a real
  output.

### Testing
- One certificate per process, the digest round-tripping with and without its hash name and
  in either case, a refusal for any other hash or length, and the DER parsing back as a
  certificate whose self-signature verifies under the key its PKCS#8 form loads to -- which
  is the check that catches a key encoding the handshake library cannot read before a
  session does.
- Sixteen checks in one burst all answered, which failed with the old capacity; an owed
  answer arming the timer after establishment, and the timer back to infinity once it is out.
- A pair of browser sessions under a fake clock: handshake and association in twenty ticks,
  the control header kept and the media headers dropped in both directions, a foreign
  payload identifier and an out-of-range stream skipped and counted, a wrong digest a
  handshake fault with no association made, a 600 KiB message crossing whole, a message past
  the ceiling refused as oversized, the timer the sooner of the two engines', and a clean
  close read as dead with no fault. The process certificate loads into the record layer and
  produces its first flight, which is the check that catches a key encoding the layer cannot
  read.
- **Against a second implementation**, ignored and run by hand: the handshake completes
  against OpenSSL's DTLS server -- cookie exchange, the server's certificate against the
  digest, the client's certificate on request -- and the association's first packet is read
  on the far side as application data. The server's standard input has to be held open;
  on end of file there it shuts the connection down, which cost a round of suspecting the
  record layer.
- Under the simulator, from a seed: both roles punch, handshake and associate in 200 ms of
  simulated time; a 600 KiB picture and eight deltas cross whole and in order over loss,
  duplication and reordering with the path's own drop count asserted above zero; two
  thousand messages arrive in order on the sound channel under the same path; a wrong
  digest is a handshake fault with no association made; a clean close reads as dead with no
  fault; on a policed path the window passes the controller's floor with a stale share in
  it and a round trip measured; and two ends beginning the association at once still
  associate. Two shells over real sockets: punch, handshake, association and a 200 KiB
  picture, then a clean close read on the far side.
- A browser's offer reads as the browser pipe with its digest, a native one as native, and
  one naming a pipe nothing defines as native. Across the boundary: an attempt described at
  the previous minor's size registers as native with the tail poisoned, one byte short is
  refused, an undefined transport value is refused, a browser attempt without a digest or
  with a malformed one is refused with its own status and description, and a browser's answer
  carries this process's digest with its hash name and an empty media key. The C harness
  does the same three things under C and C++ with warnings as errors, and the C# example
  builds.
- The latency report due at once, then on the interval whether ninety frames passed or none;
  a bare declaration reading as the base codec and a bare codec bit as the base codec plus
  it; and, end to end through the seam, a real socket and a real peer whose certificate is
  not the digest the offer named, the attempt ending with the handshake outcome inside a
  tenth of a second.

## 2026-09-14 - Continuous integration is green again

The workflow had failed on every push since 2026-08-16, at the format step, so nothing
after it had run in a month. Clearing that reached seven more layers, one per push, each
in a test's harness rather than in the product:

### Fixed
- **Format**: three files rustfmt had been asking about.
- **A lint from the newer stable** on a probe example, since the runner tracks stable and
  the machine here was one release behind.
- **The conversion tests on a runner**: the sanitizer job never installed the software
  driver; the GL fallback's tests had no EGL on either job; a device opened for a colour
  check demanded the four import-only interfaces it never calls, and Ubuntu's software
  driver lacks one; and the blocking diagnostic shared the loop's hundred-millisecond
  collect bound, which a software driver compiling its shader on first dispatch exceeds.
  Each fix is in the test helper or the diagnostic; the product's device requirements and
  the loop's bound are unchanged.
- **The sanitizer's own noise named rather than switched off**: the software driver's
  exit-time allocations and a desktop's implicit layer, in a suppression file, so leak
  detection stays on for everything the job exists for.
- **The ABI gate's nested build** finds its profile directory by name (nightly cargo lays
  the build out differently), names the target it was built for so a sanitizer stays off
  the proc macros, and builds the object unsanitized, since a C harness with no sanitizer
  runtime cannot load one.
- **A refresh-count test that starts a real pipeline** is off by default like its
  neighbours, with the run instruction.
- **The net soak** reads the thread count once it has settled and does not read the
  resident-memory slope under a sanitizer, whose quarantine of freed memory is a slope by
  design; descriptors and threads still gate in both jobs.

### Changed
- **The sanitizer job leaves the simulator's rate trajectories to the plain job.** They are
  pure-Rust simulation of the controller and took forty-nine of the job's fifty-two minutes
  sanitized; the simulator's other targets, which drive the shell's real paths, stay.

## 2026-09-14 - Logging in is a person's job

### Added
- **A Debian package**, `cargo deb -p lowlatd`: the service and its unit, the login tool as
  `lowlat-login`, the two user units enabled for every user the way the distribution enables
  its own, the environment file as a conffile at 0640 so the session token survives an
  upgrade, and the login-screen example under the package's documentation. Installed on the
  development machine over the hand-installed files: the conffile prompt kept the existing
  environment, the unit in force moved from `/etc` to the package's, and the service restarted
  onto the packaged binary with the helper and the tray reconnecting.
- **A host that is installed and not yet logged in exits cleanly**, saying what is missing and
  where it goes. It used to fail on the missing session, which under `Restart=on-failure` is a
  restart every two seconds from the first boot until somebody logs in.
- **`scripts/kessel-login.py`**, standard library only: logs in to the signaling service with
  an email, a password and an optional second factor, says who it logged in as and which peer
  the host will be, and with `--install` writes the session into the unit's environment file
  and restarts the service; `--logout` revokes the session that file carries. **Not in the
  daemon, deliberately.** Logging in can need a second factor or a confirmation from the
  account's mail, so it is interactive by nature; and the service keeps a token alive by
  holding its signaling connection, which the daemon already does, so a token obtained once
  lasts until the machine has been off for a week. A refusal is reported in the service's own
  words: a wrong password, an address that has to be confirmed by mail first.
- **The helper and the tray start with the session.** Two user units, `lowlat-session` and
  `lowlat-tray`, part of the graphical session's target and wanted by it, so a login starts
  both and a logout ends both, on every desktop that runs its session under the user manager.
  Enabled for every user. The tray's Quit stays quit until the next login or a `systemctl
  --user start`; the helper is restarted only if it fails, since being replaced by a newer
  helper is its one deliberate exit.

## 2026-09-11 - The tray, drawn by the desktop

### Added
- **`lowlatd tray`, the same binary in a third role.** It links no toolkit: the desktop's own
  panel draws the icon and the menu from a status notifier item this describes over the
  session bus, so the only reason the tray was to be a separate program is gone, and the
  reason the helper is not one -- two sides of a private protocol shipped in one file cannot
  disagree with each other -- applies to it as it stands. The role is selected by the first
  argument and nothing else, like the session's.
- **What it shows and what it asks.** A line saying what the host is doing -- idle, waiting
  for a display, or the output, size, rate, ceiling and codec being streamed and how many are
  watching -- a kick per seated guest, the rate ceiling as a choice of four, and quit. A click
  is a frame to the service; the answer is the state the service pushes back, so a guest gone
  from the list or a rate marked is the acknowledgement.
- **The service tells every tray what it is doing**, on connect and on change and not on a
  repeat: the state is worked out each pass while a tray is attached and sent only when it
  differs from what was last sent, and nothing is worked out for nobody. A tray connecting
  between changes is told the last state at once.
- **A host action names who asked for it.** The connection's credentials are on the line that
  records a kick and on the line that records a change to the stream, which is what keeps
  local authorisation a deferral rather than a gap. A change asked for by a tray goes through
  the same reader a guest's request does, so the two cannot drift.
- **The item survives the panel.** The register is repeated whenever the name that draws
  items changes hands, and a service restart reads as a passive item that comes back active
  when the service does.
- **A guest arriving or leaving is a desktop notification**, put up by the tray through the
  session's own notification service the way any application does. **Connected, not seated,
  on both edges**: a guest has a number from the answer onward, before its media path exists,
  so the toast is for the path coming up and for a guest that had come up going away, and an
  attempt that never got that far is not news. What a tray finds already there when it first
  looks is shown, not announced.
- **A guest is named.** The offer carries the peer's account name and the daemon dropped it;
  it is carried now, so a toast and a kick entry read `Guest#3 someone@example.org`, the seat's
  number first because that is what the log and the roster know the guest by, and the name
  where the service gave one.

### Testing
- The menu is walked back out of the bytes it was written as, and the rate in force is the
  one marked; every separator's number is nothing to click. **The last assertion failed first:
  the separators were numbered into the rate range, so a clicked separator was a request for
  9000 Mbps.** The ranges no longer meet.
- A tray is told the state on connect, on change and not on a repeat; what a tray says is
  queued as an action with its credentials and what a helper says is not, driven through the
  real dispatch. **Both were confirmed to fail** with the branch bent.
- Live, against the running service: the bus's own tool decodes every property and the whole
  layout, a rate click and a kick click both land on the service's log with the tray's pid and
  uid, a separator click lands nowhere, six trays attached and detached with the service and
  the helper untouched, and a service restart under a tray is one reconnect 250 ms later.
- Who is announced is pinned without a desktop: a path coming up is an arrival, a guest that
  had come up and is gone is a departure, and a seated attempt is neither on either edge. An
  ignored test puts one notification on a real desktop and asserts the server answered with
  an id, which is the one check that catches a body marshalled wrong.

## 2026-09-10 - The display is the default, the turn is followed, the mode is asked for

### Fixed
- **A host streamed the generator unless told `--capture`**, and the packaged unit did not say
  it, so an installed service would have streamed a test pattern. The display is now the
  default and **`--synth`** asks for the generator; `--capture` is gone. A host that cannot reach
  the display says so at startup -- before it has advertised a stream it could never produce --
  and names both ways out: the capture privilege, or `--synth`. Nothing lit is waited for, not
  refused, because the session may not have started yet.
- **A display the session had turned streamed on its side.** A turned display is drawn turned
  into a framebuffer that keeps its landscape shape, and nothing below the session says by how
  much; the header declared whatever `--rotate` was told, which was a startup flag about a
  display it never looked at. The session's transform now arrives with the layout, the header
  declares it, and `--rotate` is gone.

### Added
- **A guest's request for a size or a turn is asked of the session**, which owns the display,
  over the compositor's own output-management protocol; the stream takes no part and follows
  whatever the display becomes. One request outstanding at a time, on a deadline at both ends,
  and a helper that does not answer is dropped rather than waited for. A session with no
  mechanism, or no session at all, refuses with a reason. This is the channel's first request,
  and the deadline every request was to carry landed with it.

- **The session's layout thread stopped after its first quiet second.** The watch answered the
  same thing for a read that timed out and for a connection that closed, and the loop took the
  first for the second; its change detection had been proven through a probe that loops on
  time, so the helper carried its first layout and never another. Seen live as a turn the
  session applied and the stream never heard of.
- **A pointer read off a turned display arrived lying down.** The pointer plane is drawn
  turned with the rest of the framebuffer, and a peer sets its own pointer from the picture,
  so the picture is turned back before it is encoded, and the drawn part's place is turned
  into the desktop's orientation, which is the space the hotspot is learned in.

### Changed
- **The mode of a display the session owns is asked for rather than never set.** The earlier
  decision rested on the display device refusing every client but its owner, which is still
  true and is no longer the point: the owner takes requests, and was measured setting a real
  mode in a fifth of a second.

## 2026-09-09 - The desktop's shape is watched, not read once

### Fixed
- **A display added while a stream runs left absolute input mapped against the desktop as it
  was.** Where the captured picture sits was read once, when the display opened, and never again:
  adding a display does not change the captured output's own size, so nothing rebuilt and nothing
  re-read. The absolute axis is spread over the whole desktop, so every position came back scaled
  by the ratio between the old extent and the new one and the far part of the screen could not be
  reached at all. Rearranging or removing an output is the same stale read.

### Added
- **The session reports its layout, and every change to it.** This was planned as a question the
  service asks and it is a signal: the answer has to be right whenever a guest moves its pointer,
  which is continuously, so a host that asks once is silently wrong from the moment somebody
  plugs a display in.
- **The connection is the subscription.** A session re-describes an output when it moves and
  announces one that appears, but only to a client that is still there -- a query that opens,
  reads and closes learns the layout once and can never learn that it changed. The helper holds
  its own session's connection open; a service with no helper keeps the one-shot reading, which
  was always right for the one-output case.
- **Events are not changes.** A session re-sends every field of an output it re-describes, most
  of them unchanged, so what is reported is a layout compared against the last one rather than
  the arrival of anything.
- **An output that goes away takes its rectangle with it.** Left behind it keeps contributing to
  the bounding box the axis is spread over, so a desktop that shrank would go on being mapped at
  its old width.
- **The service repeats what it worked out on every pass**, because the stream publishes its own
  one-shot reading whenever a pipeline is rebuilt, and without this a rebuild for any reason at
  all would quietly put the stale answer back.

### Testing
- The change detection is pinned without a compositor: an output appearing and one going away are
  both changes, and a description repeating what it already said is not. **Both were confirmed to
  fail** -- with every event treated as a change, and with a departed output left in place.
- The layout crosses the channel unchanged, including an output described only in part, and the
  bounding box it reduces to is asserted rather than the fields alone.
- A live test against this session, off by default: the watch's layout agrees with the one-shot
  query for every output, and a desktop nobody touched reports no change -- which is the failure
  that would look most like working.

## 2026-09-09 - The frame rate comes from the display

### Added
- **A rate a guest asks for over the configuration message is clamped to the display as well.**
  It was applied as asked, under a comment saying the display bounds it anyway. The display
  bounds the rate and not the number, and the number is what the encoder's per-frame budget is
  divided by: a guest asking for four times the display's rate got the display's rate with a
  quarter of the budget for each frame. Zero stays no change, as it is for the rate ceiling
  beside it.
- **The output listing is enumerated once per configuration message**, where describing what is
  running and checking what a guest asked for each read the devices separately. Two reads of one
  machine is how the two answers come to disagree about what is lit.
- **`--fps` absent now means the captured output's own refresh rate.** It is the one answer this
  program cannot give before it has looked at a display, so it is carried as zero and settled
  where the display is opened.
- **A rate that was asked for is clamped to the display**: `min(asked, refresh)`. Bounding it in
  the loop was never enough on its own. The frame clock caps the rate and the display's present
  sets the phase, so a stream asking for more than the display can present already ran at the
  display's rate -- but the number it asked for is also what the encoder's per-frame budget is
  divided by, so asking for twice the frames halved what each frame could spend and produced a
  worse picture at the same rate.
- **The refresh figure is computed where the mode does not carry one.** A mode filled in by a
  driver states it; one built by userspace leaves it zero, and then the timings say it: the pixel
  clock over the whole frame including the parts that are not picture.
- **Resolved on every build rather than once**, so an output switched while a stream runs is
  followed, and published where the loop paces from rather than only where the encoder is
  configured.
- **The output listing carries it too**, so a client that asks for the configuration before a
  stream exists is told a rate rather than the zero that means "follow". Same rule as the
  picture's size one field along: before a display has been opened, the display's own answer is
  what the stream is about to produce.

### Testing
- The rule is pinned three ways -- a ceiling above the display is clamped, a ceiling below it is
  honoured, and nothing asked takes the display's rate -- and **two of the three were confirmed
  to fail**, with the clamp removed and with the follow removed.
- **The first test written for the guest's half tested nothing**, and removing the clamp under it
  did not make it fail: the message handler returns early when nothing is streaming, so the
  branch was never reached. The decision moved out into a function of its own, which the test now
  drives directly; both halves of it were then confirmed to fail.
- Read against three real displays on three different cards, and **checked against what the
  desktop itself reports**: 1920x1080@60, 1920x1200@60 and 2560x1440@120, matching in every case.
  A figure that agreed with itself and with nothing else would have looked identical.

## 2026-09-09 - Copied text crosses in both directions

### Added
- **The clipboard, behind `guest_clipboard`.** `send` is a guest's text arriving on this
  desktop, where a person still has to choose to paste it; `both` adds the direction that ships
  whatever the person at this machine copied. An owner is `both` whatever the setting says, and
  **anything unrecognised is off**, so a typo cannot open a clipboard. The setting is said out
  loud at startup, because which way it is set should not have to be inferred from behaviour.
- **The session owns the selection, because nothing else can.** Putting text on a clipboard is
  announcing that you own it and the bytes are asked for later, when somebody pastes, so
  whatever serves it has to still be running then. That is the desktop's own clipboard
  component here; another desktop needs another mechanism behind the same capability, and one
  that has none announces that it has none.
- **A thread of its own for it**, because owning a clipboard is a wait: the desktop says when
  its selection changed and nothing says when it will. One connection does both directions,
  which is also what keeps the echo out -- what this host sets, it remembers, so the change it
  causes is not read back and handed to the guest that caused it.

### Fixed
- **The log printed the body of every application message.** Having the exact bytes beside the
  question is what makes a wrong answer findable, and that reasoning inverts for the identifiers
  carrying what somebody typed or copied: the same line turns the log into a transcript of a
  desktop. Length and identifier for those, exact bytes for the rest, in both directions.
- **A stray terminator no longer reaches a desktop's clipboard.** The wire counts one and the
  layer that reads it takes one off; a peer that sent two would otherwise leave a byte on
  somebody's clipboard that is invisible until it is pasted into something that minds.

### Testing
- The three-valued setting: every unrecognised spelling is off, the milder direction is
  available on its own, and an owner is not a guest.
- A live test against a real desktop, off by default, asserting **both** halves: what this host
  sets is not reported back as a change, and a change made on another connection is. Asserting
  only the first would pass equally well on a connection that hears nothing at all.
- Driven end to end against a running service: the helper announces `idle` and `clipboard`, and
  a copy made on the desktop arrives at the service.
- **The tests that share the helper register are serialised.** What the service pushes goes to
  every helper, which is right for a service and wrong for tests running side by side in one
  process, where one test's message lands in another's socket.

## 2026-09-09 - The screen stays awake while somebody is watching

### Added
- **The idle inhibitor, the helper's first real customer.** A screen blanking during a session
  is the desktop doing exactly what it was told, and nothing below the session can argue with it,
  so the session is asked to stand its screen saver down while a guest is connected and to let go
  when the last one leaves.
- **Pushed as a state, not asked as a question.** It is state the service owns and the session
  acts on; asking would mean waiting on a process in somebody's session for an answer nothing
  needs. Sent on the change rather than on a timer, because a state repeated can arrive out of
  order with the one that replaced it.
- **Just enough of the session bus, written out here.** The whole of what is needed is two calls
  on one interface, and a client library for that bus arrives with an executor this program keeps
  to signaling. **The connection is the lease**: what comes back lives exactly as long as the
  connection that asked for it, so a program that asks and exits has not asked at all -- which is
  why the ordinary command line tools for that bus cannot hold one, and why this belongs in the
  agent whose lifetime is the session's.
- **A helper that finds no screen saver says so**, and the service gives the honest answer for
  that session rather than waiting on one. The lease is also let go when the socket goes: held
  while it is asked for, and a connection that has gone is nobody asking.

### Fixed
- **A header field carrying a signature was written as a string.** A signature counts its length
  in one byte where a string counts it in four, so the call went out three bytes long and the bus
  closed the connection without saying why. Found on the first call that carried a body: the one
  before it has none and worked, which is what narrowed it.

### Testing
- The lease reaches the helper holding the place and reads back as the state it was sent as, and
  three other things on the channel do not read as one.
- A live test against a real session bus, off by default. **What it can assert is bounded and the
  bound is the interface's**: the screen saver answers whether it is active, never who asked it
  not to be, and the desktop's own list of what holds the machine awake is a different interface
  that does not carry these. So it asserts the real service answered a well formed call with a
  cookie of its own -- which is exactly the assertion that caught the signature field above.
- **The register of helpers is one static for the program**, so the tests that read it were
  changed to ask whether a process holds a place rather than to count what is in it. Counting
  passed alone and failed beside a second test that registers.

## 2026-09-09 - A helper announces what its session can do

### Added
- **The first frame carries what the sender can do**, and the service records it per connection.
  The mechanisms behind pointer visibility, the idle inhibitor, the clipboard and the display
  layout differ per desktop and one of them offers no protocol at all, so a helper says what it
  found and the service answers the honest way for the rest. This is what makes "absent is not
  degraded" a per-customer answer rather than an all-or-nothing one. **A name this build does not
  know is passed over rather than refused**, unlike a version, which says the framing itself may
  differ.
- **One helper to a session, newest wins**, keyed by the user -- the nearest thing to a session
  the credentials carry. Two sessions belonging to one person is the case that gets wrong, and
  only one of them is in front of the screen.
- **A session agent reconnects rather than exits.** It outlives the service by design: a system
  service restarts and a session does not, so losing the socket is a wait rather than an ending.

### Fixed
- **A replaced helper displaced its own replacement, and the two traded the place forever.**
  Found in a live run rather than in a test, because both halves are individually correct: newest
  wins, and a helper that loses the socket comes back. From the session side the two closes look
  identical, so the service now says which it is before closing a connection it ends on purpose,
  and a helper told it was replaced stays gone.

### Testing
- Capability names round trip, an unknown one is dropped, and a second helper for one session
  replaces the first -- takes its place, tells it why, and closes it. **Both halves of that were
  confirmed to fail**, with the displacement removed and with the close removed. The close check
  is on a deadline and asserts the error kind, so a replacement that closed nothing fails rather
  than hangs.
- The two-helper case was then driven end to end against a running service, which is where the
  ping-pong was found.

## 2026-09-09 - The session side has a socket to connect to

### Added
- **The role is the first argument and nothing else.** The two roles run at different privilege,
  so a file that can be talked into the wrong one is a security defect rather than a bug. A flag
  is matched wherever it appears in a command line and an argument in first position is not, and
  the role is decided before any flag is read, because a role that depends on a line having been
  scanned is a role a line can be written to change. The boundary landed ahead of the agent it
  protects, so nothing is ever added to the wrong side of it.
- **The service listens and the session connects outward**, on a known path. That removes the
  problem rather than solving it: nothing discovers a session, drops privilege or guesses which
  desktop is running, and a connection arrives with an identity because a local socket carries
  the peer's credentials.
- **Length-prefixed frames with a JSON first frame** carrying a version and a role. A version
  this build does not speak ends the connection rather than being worked around: both sides ship
  in one file, so the only way to see a mismatch is a stale process, and continuing with one is
  how a stale process becomes a wrong answer.
- **A thread rather than the runtime**, which stays signaling's. A socket carrying a handful of
  messages a second does not need an executor to read it.
- **The credentials are recorded and nothing gates on them.** A host action has to be able to
  say who asked for it; the criterion that would read them is deferred, and the socket's mode
  says so rather than hiding the deferral in a file permission.
- **Only the first frame is on a clock.** A helper that has announced itself is long lived and
  silent by design -- it speaks when its session changes -- so a deadline past the greeting would
  drop exactly the quiet ones.

### Testing
- A frame survives a round trip, a declared length over the cap is refused before it is believed,
  and four shapes of unusable greeting are each refused.
- **A real bound socket, accepted, rather than a socket pair**: a pair is one process at both
  ends however the credentials are read, so only a bound path exercises the bind, the mode it is
  left with, and the accept. **Both new checks were confirmed to fail** with the mode narrowed
  and with the version comparison removed.

## 2026-09-08 - A guest can ask for the attention chord

### Added
- **`Ctrl+Alt+Del`, typed on the asking guest's own keyboard.** The combination is taken by the
  operating system a client runs on before any application sees it, so a remote user physically
  cannot send it as keystrokes and asks the host for it instead. The request is an application
  message with an empty body and it is answered where the rest of this host's application
  protocol lives, not at the boundary: input comes from guests, and a general "inject these keys"
  call would be a different decision.
- **The chord is typed rather than passed through**, both modifiers down, the third key down,
  then all three up in reverse. Whatever the guest was already holding of the three ends up
  released, which is what the chord leaves behind on a real keyboard too.
- **A text console is refused.** In front of a graphical session the combination reaches the
  compositor and produces its leave dialog, which is what a client means by asking. In front of
  a text console the terminal translates it and the machine restarts. The foreground terminal's
  keyboard mode separates them in one request; no terminal at all is not the dangerous case and
  is allowed.

### Testing
- Two named tests: the chord releases every key it pressed, including one the guest was already
  holding, and a guest without the keyboard permission cannot ask for it. **The first was
  confirmed to fail** with the release half removed.
- **The reported stuck key did not reproduce and the expansion was re-read instead.** Two tests
  pin the shape it was reported in -- a letter typed under a held modifier leaves nothing held,
  and a modifier absent from a peer's modifier mask releases nothing, since that mask is the
  peer's platform reporting itself at one keystroke rather than a state to act on.

## 2026-09-08 - Every key a guest sends can be read off the log

### Added
- **A line per keyboard message, naming what the expansion did with it.** A key that will not
  release on the far side has two causes with the same symptom and different fixes: a release the
  peer never sent, and a release this host dropped because it had no matching press recorded. The
  message stream on its own tells those apart only if it can be read, and the per-opcode census
  says the first of each kind and nothing after. The line carries the peer's code, its modifier
  mask, the direction, the kernel key it mapped to, and which of `sent`, `not-held` and `no-key`
  happened.
- **`--verbose` on the daemon**, which is what turns it on. Nothing else in the program says
  anything at this level, so in practice the switch means "log every key as it is expanded". The
  line is not on the trace level, because that one is compiled out of the build a live run uses.
- **The lock tap says so too.** The modifier mask is the peer's platform reporting itself at that
  keystroke rather than a state this host can rely on, and a mask whose lock bit comes and goes
  makes this host tap the lock key in the middle of somebody's typing. That is invisible in a
  stream of injected events and obvious in one line.

## 2026-09-08 - A settled picture is re-coded, so still text sharpens

### Fixed
- **Duplicate suppression had no exit, and still text kept whatever quality the motion that drew
  it could afford.** The frame carrying a scroll or a window switch is coded against that
  instant's budget; once the picture stops changing nothing re-codes it, so the softness stays
  for as long as the desk is left alone. The heartbeat does not help: it submits the same picture
  once a second, which codes as almost all skip and refines nothing.
- **A settled picture is now submitted for a bounded run.** A picture that changed re-arms the
  run; one that did not spends a frame of it. Re-coding a still scene is what refines it -- the
  encoder runs a variable rate against an average far above what a still scene costs, so each
  unchanged frame is cheap, the budget goes unspent, and the quantiser walks down. This is the
  bounded form of what asking for every picture already does, and a desk nobody is touching stops
  costing frames once the run is out.

### Testing
- The rule gains two assertions -- a settling picture is sent, and an unchanged one is suppressed
  again once the run is spent -- and **the first was confirmed to fail** with the exit removed.

## 2026-09-08 - The video buffer is three frames, not one

### Fixed
- **A frame could not exceed `bitrate / fps`, so a scene change was quantised until it fit.**
  The buffer was exactly one frame's budget, which forbids any frame from spending more than
  its share however little the frames around it cost. A scroll or a window switch is precisely
  the frame that needs more, and a still picture then keeps whatever quality the motion that
  drew it could afford, because nothing re-codes it afterwards. Measured on a live 2K stream
  where the transport was idle throughout: the send window peaked at 18 of a hundred, nothing
  went stale, and no congestion event was declared, so none of it was the rate controller.
- **The buffer is now `min(768 kbit, one frame x 3.1)`.** The argument the single frame was
  chosen on -- that a larger buffer smooths bitrate across frames, which is queueing, and those
  bits arrive late rather than not at all -- is sound, and the number was still wrong. Bounding
  the buffer is what keeps the smoothing from becoming an unbounded delay; refusing to smooth at
  all is a different and stricter thing than it was reasoned to be.

### Testing
- The arithmetic is pinned at three rates and two frame rates, including the point where the
  ceiling starts to bind, and **was confirmed to fail** with the multiple returned to one frame.

## 2026-09-07 - An adaptive congestion setting, and a configuration that is not zero

### Added
- **A fourth congestion setting, `adaptive`, with nothing behind it yet.** The three levels are
  the whole of the detector and each is a tuning of it; adaptive runs level 1's tuning and
  reserves a place for host-local signals that see what the window floor hides. It is a seam,
  not a feature: it exists so a signal which earns its measurement becomes a setting rather than
  a rebuild, and it draws the line that matters -- **an addition beyond the three levels sits
  behind it, a correction found in them is fixed in them**, because a correction that has to be
  asked for is a defect left on by default. Recorded as deferred in the plan so that an empty
  setting is a decision rather than an oversight.
- **`lowlat_host_config_default`, and a null configuration means it.** Every enumerated field is
  validated rather than clamped, so a structure the caller zeroed is a *valid* request for the
  first variant of each -- including the most aggressive congestion level -- and the boundary
  cannot tell that apart from an application that meant it. There was no way to ask for the
  defaults, and the obvious way to build a configuration asked for something else.

### Changed
- **`LOWLAT_CG_LEVEL_LEGACY` is now `LOWLAT_CG_LEVEL_AGGRESSIVE`.** The value never selected an
  older scheme; its thresholds are all zero, so every outstanding fragment classifies stale and
  congestion is declared on every pass once the window passes its floor. The value did not move
  and the behaviour did not change; the name stopped misdescribing it. This surface is ours and
  carries no inherited compatibility, which is what makes correcting a name cheaper than keeping
  a wrong one ([06 §11](06-api.md)).
- Every settable configuration field now states its default beside it.

### Testing
- Three checks added and **each broken on purpose first**: defaults that pick the aggressive
  level, a null configuration refused instead of taken as the defaults, and the pointer hold
  drifting from the one figure the arbitration was tuned to.

## 2026-09-07 - The retransmission timeout is linear, and the spec called it exponential

### Fixed
- **The retransmission timeout was described as exponential in the retry count. It is linear.**
  The formula in §9 was always stated correctly and always implemented correctly, so no
  behaviour changes; only the description of it was wrong. Each retry adds one `2 * srtt`, so
  the series runs 2, 4, 6, 8 times the round trip rather than doubling. §9 now says so, names
  the series, and points at the outstanding fragment cap as what actually bounds
  retransmission -- on a fast path the 50 ms floor swallows the multiply until
  `(n + 1) * srtt` passes 25 ms, so the timeout barely backs off at all.
- **The word was load-bearing, which is why it is worth an entry.** "Exponential" implies a
  backoff that self-limits. This one does not, and any future change that filters round-trip
  samples would be relying on exactly that property to carry the timer while samples are dry.

### Testing
- **The regression test asserted only that the timeout grows, which an exponential
  implementation also satisfies.** It now pins the constant step between successive retries,
  and was confirmed to fail against a doubling `rto_ms` before being taken.

## 2026-09-06 - A guest's line says what it was allowed and what it was coded in

### Changed
- **The rate allowance and the codec are on each guest's progress line.** A guest's picture is
  decided by the two together, and a room that gains a less capable guest changes both at
  once: the rate divides by the room, and the codec drops to whatever every seated guest can
  decode. Neither was visible from the rate a guest actually used, so a session where one
  guest's picture got worse because a *different* guest arrived read as a mystery. The
  allowance is published where it is decided, beside the congestion count.

### Not changed, deliberately
- **The rate reported to a guest is still the undivided one.** That key is also how a guest
  asks for a change, and the request is applied as given. Reporting the divided figure would
  have a client's panel echo it back as the new configured rate, so every guest that joined
  would ratchet the room down toward the floor. The wire figure means "the rate you may ask
  for"; the log line is where what a guest gets is stated.

## 2026-09-04 - Staleness asks whether the path got slower, not whether it is slow

### Changed
- **A fragment's staleness is judged against the round trip that held when it was queued.**
  The second staleness clause compared the smoothed round trip against a fixed
  hundred-millisecond budget, so it asked whether the path is slow rather than whether it got
  slower: true of a bad path from its first frame, never true of a good path going bad, and
  the second is the case the clause exists for. On a link whose queue was building it said
  nothing until the round trip passed an absolute figure the level sets at 130 or 200 ms. Each
  fragment now carries the round trip as it stood when it was queued, stamped once and never
  restamped, so a fragment the outstanding cap held back is compared against the path from
  before the queue built.
- **It restores a counterweight the fixed budget had removed.** Round-trip samples come from a
  fragment's first send and are not filtered, so retransmissions inflate the smoothed figure
  during congestion, which loosens the first staleness clause exactly when it should tighten.
  An inflating round trip tightens this one by the same motion, because it is measured against
  its own past.

### Measured
- **Clean paths are untouched, which is the result that mattered.** The trajectory harness's
  three lossless profiles -- still, 2 ms jitter, and 2 percent reorder -- are bit-identical
  before and after, for all three controller shapes. A staleness rule that fired on a healthy
  path would have shown up here.
- **Under genuine stress it stops overshooting.** At an 8 Mibit/s cap the rate settles at 6.56
  where it settled at 8.31, with **delivered throughput unchanged** at 5.13: the old figure was
  a ceiling the path could not carry. At 5 percent loss the rate settles at 4.63 against 5.67,
  with delivered 4.38 against 4.47 -- two percent less carried for a rate a fifth lower. One
  more decrease at the cap, two fewer under loss.

## 2026-09-04 - A fragment delivered out of order is counted as delivered

### Fixed
- **The delivered-bytes figure dropped a fragment every time the peer named one ahead of its
  cumulative count.** A receiver may name a fragment it stored out of order while still
  missing something below it; the sender clears that fragment there, which took it out of the
  walk that sums what the cumulative advance covered, so its payload never reached the figure
  at all. One fragment per such acknowledgement -- and they happen precisely under the loss
  and reorder that the delivered figure is read for, so the offered-against-delivered picture
  read worse than the path actually was. On a clean in-order path nothing names a fragment
  ahead of the cumulative, delivered tracked offered exactly, and the defect was invisible.
  The bytes are now counted where the fragment leaves the outstanding set; the two regions are
  disjoint, so nothing is counted twice.

## 2026-09-03 - A fragment is counted once, and the congestion count is proven to arrive

### Changed
- **The published fragment count takes first transmissions only.** It counted every write,
  retransmissions included, which made it grow with the very counters a reader divides it by:
  a loss rate computed from it read low, and read lower the worse the loss got. The byte
  counter still takes both, because that one answers what the path was made to carry and is
  what the rate controller steers on. The two now mean different things deliberately, and
  both say so.

### Verified
- **The congestion count is published, and the check has been shown to fail.** The
  controllers live on the encode loop's thread and the guest that reports telemetry does not,
  so the seat is the only path between them -- and every live run so far read zero, because
  nothing congested. A count that has never moved is indistinguishable from a publish that
  never happens. The test drives a congested window through the real tick and reads the count
  back through the handle a guest holds; removing the publish makes it fail, and it holds the
  total across a clean pass, because what a guest reports is what congestion has cost it for
  the whole session rather than on the last frame.

## 2026-09-03 - A roster figure is always a number, and per-frame timing is deferred

### Fixed
- **A figure that is not a number would have cost the whole roster, not one field.** The
  readers this body is written for require every metric key to be a JSON number and abandon
  the entire guest list -- every guest, not the one bad block -- when one is not, taking with
  it everything the roster gates. A non-finite float serialises as a null, which is a token
  and not a number, so a single NaN anywhere would have deleted the room from a reader's view.
  Nothing upstream produces one; a non-finite figure is now written as zero at the boundary so
  that this can never become load bearing, and the test feeds one through five blocks and
  asserts all forty values survive as numbers.

### Deferred
- **Per-frame timing telemetry ([01 §11.2](01-protocol.md)) is not implemented, deliberately.**
  It is the only source for six of the series a reader's performance graph draws -- video
  total, capture and frame time, and the three audio equivalents -- and those read zero
  against this host. It is diagnostic only: nothing renders, decodes or steers on it, the
  ordinary stats a reader shows come from the roster and the encode-latency message, and both
  are now correct. Two things must be settled before it is written, and neither is settled:
  the flag that gates emission is received and ignored, so a reader asking for the telemetry
  currently gets no answer either way; and **the order of the four video values is not
  established** -- the order recorded in §11.2 and the order a reader's own structure holds
  them in disagree on the last two, so implementing from either today would ship three correct
  series and one silently transposed. The audio form carries three values and has the same
  question.

## 2026-09-02 - The roster carries each channel's own numbers

### Fixed
- **The guest list reported zeros where a reader expected telemetry.** Every metric block in
  the roster body was filled by a helper that returned a row of zeros, five times per guest,
  while the numbers those blocks describe were already live one call away. A stock reader
  paints the roster over the figures its own messages gave it, so the effect was not a
  missing value but an alternating one: the encode figure flipped to "not reported" and back
  once a second, because two sources disagreed and only one of them was telling the truth.
- **Congestion events were counted and never published.** The counter existed in the rate
  controller and the field existed at the boundary, and nothing joined them, so an
  application reading what congestion had cost a guest read zero however hard the path was
  working. The controller lives on the loop's thread and the guest that reports it does not,
  so the count is published to the seat where the guest can reach it.
- **A peer's decode time was parsed and dropped.** It is the one figure in a guest's
  telemetry no host can measure, a stock client volunteers it unprompted, and it was being
  read off the wire and discarded. It is now stored against the channel it names. **A report
  that names no kind is taken as video**, which recovers the figure from an older peer that
  predates the field; no peer sends a kind of zero meaning anything else.

### Changed
- **`lowlat_metrics` gained a channel dimension, and it is named rather than numbered.** A
  number would be a stream index, and this host produces one stream and switches which
  display feeds it. What genuinely differs is the channel, so `control`, `audio` and `video`
  each carry a `lowlat_channel_metrics`: fragments sent, retransmissions by cause, the rate,
  what the payload cost to produce, and what the peer says it costs to decode. The figures
  that are the same across channels stay where they were -- one round trip, because there is
  one path under all of them, and one congestion count, because video is the only channel a
  rate controller steers.
- **The roster is repeated every two seconds, in time rather than in frames.** Membership
  changes on an event and the message was sent then; the telemetry inside it changes
  continuously and nothing announced that. A frame count is the obvious spacing and it is
  wrong here: a still desktop is coded at a frame a second, so a count meaning two seconds
  under load stretches to two minutes of stale numbers exactly when a reader is watching.
  Nothing is sent while the room is empty.
- **The send ring counts fragments beside the bytes it already counted**, on the same terms:
  a retransmission moves both, because what the counter answers is what the path was made to
  carry. Reported counters pin at their width rather than wrapping -- a wrap reads as a
  session that has just started, which is wrong by an unknowable amount.
- **Sound is timed around its codec**, on the same terms as the picture's figure, so the
  audio channel reports what its payload cost rather than a zero.

### Verified
- `cargo clippy --all-targets -- -D warnings` and the full suite green: eight new tests
  covering the decode report landing on the channel it names, the kind-zero fallback, an
  unknown kind landing nowhere, a counter pinning rather than wrapping, the fragment count
  including retransmissions, and the roster body carrying each channel's numbers with the
  stream array still three long and its unused entries entirely zero.

## 2026-09-01 - The public header is spelled and annotated like a C SDK

### Changed
- **Every type is `typedef enum X { ... } X;` and every use is the bare name.** The
  enumerations were generated with their width named, which only C23 and C++ have syntax
  for, so each carried a `__STDC_VERSION__` fork -- a macro left undefined by MSVC in its
  own default C mode -- and the same name meant an enumeration under one standard and an
  integer under another. The width that bought is now asserted at compile time in the
  header's own translation unit, on the three enumerations that are used as types; the other
  seven only name values of fields carried as plain integers, so their width reaches
  nothing. The generator ties the tag to the keyword and offers neither alone, so keeping
  the tags -- which is what lets an application forward-declare a handle -- would have meant
  `enum lowlat_status` at every signature and every field. The header is post-processed
  instead, in the same step that regenerates it and compares.
- **`LOWLAT_NOEXCEPT` on all twenty-nine declarations.** Nothing here unwinds: a panic is
  caught at the boundary and comes back as a status, so a C++ caller emitting landing pads
  around every call is paying for an exception that cannot arrive. It expands to `noexcept`
  in C++ and to nothing in C, and it tests `_MSVC_LANG` first, because MSVC reports
  `__cplusplus` as 199711L unless it is asked not to and the annotation would have been
  silently dropped on the compiler that most wants it.
- **The documentation is the C toolchain's dialect.** `///` rather than `//`, `@attention`
  for the caller's obligations, and a name in backticks for the cross-references. The
  definitions keep `# Safety` and rustdoc links, which is what clippy and rustdoc read; the
  translation happens on the way out. The references to these documents also pointed three
  levels up from where the header lands and now resolve from `include/`.
- **Every parameter and every return is documented**, sixty-eight of the first and
  twenty-six of the second, in the form an editor renders as a table beside the call. The
  names are checked against the signatures mechanically rather than by eye, in order, and
  the generation refuses to write a header where the two disagree. The returns were read out
  of the implementations: the deliberate panic answers the internal error and poisons the
  handle, and the code first written for it here did not exist.

### Measured
- **`noexcept` is free at runtime and not free to go without.** The hot loop is identical
  instruction for instruction and the p50 is 0.901 ns against 0.902 -- the landing pad it
  removes sits past the return, which is what zero-cost unwinding means. Compiling a
  translation unit that calls all twenty-nine with something to unwind takes **26.1 ms
  against 35.5 ms**, and the object is **8.8 KB against 18.0 KB**: no `.gcc_except_table`,
  no cold unwind code, and a third of the `.eh_frame`.
- **The width annotation never reached code.** The shared object's `.text` is identical in
  size and hash with the enumerations generated either way. It only ever described the C
  side, which is why asserting it there costs nothing to give up.

### Learned
- **Precision loses to what renders.** The editor tooling most applications read this
  header with knows a fixed set of block commands and drops every other one silently, taking
  the text under it along with it. `@pre` is the accurate word for a caller's obligation and
  it vanished; `@return` is not in the set either, only `@returns`. A cross-reference is the
  same trade the other way: `@ref` links in a generated site and reduces to undistinguished
  prose in a tooltip, so a name keeps the backticks it already had and is code in both. None
  of this is visible from the header, from the generator, or from a compiler -- only from
  the thing that displays it.
- **A documentation generator documents a file's members only when the file itself is
  documented.** Without a `@file` block the header indexed twenty-two structures and nothing
  else: every function, enumeration, constant and typedef was skipped however carefully it
  was commented, and every cross-reference into them failed to resolve. Adding one block
  took the index from twenty-three entities to two hundred and forty-one. This is not
  visible without running the generator, and it is a hole that outlives whoever wrote the
  comments.

## 2026-09-01 - A declared capability is a preference, and preferences degrade

### Changed
- **What a guest declares is a preference, and one the host cannot meet ends nobody.** A client
  offers the codec and both colour axes as "prefer this if the host has it" and follows what the
  stream turns out to be, so none of them decides whether a guest can be served. Three behaviours
  followed from reading them as requirements and all three are gone.
- **The guest that asked is no longer ended when its request will not build.** The reasoning was
  that a peer rebuilds its decoder the moment it asks and would be holding one for a stream that
  never arrives; that is true of a peer which cannot decode what it is sent, and a refused
  preference is not that. With the kick goes the whole mechanism that remembered whose request
  was being tried. Ending a session over a preference is the one thing a preference must never
  cost.
- **A screen is kept and a preference is dropped, not the other way.** A guest that asked to look
  at another output and landed on hardware that cannot code the running colour was silently put
  back on the screen it asked to leave -- from its side, the request appeared to do nothing. The
  axes now come off one at a time on whatever output is current: ten-bit colour, then full
  chroma, then the second codec. Depth first because it costs the most bytes for the least
  visible difference, the codec last because dropping it doubles the rate for the same picture.
  Only a device that refuses the baseline reaches past that, where the screen goes back as the
  last resort.
- **What was dropped is remembered against the device.** The guests go on declaring what they
  prefer, so without it the loop wants the dropped axis back on the very next pass, rebuilds,
  fails the same way and drops it again -- a stream spending itself rebuilding. It clears when
  the captured output moves, because what one card refused says nothing about the next.

### Fixed
- **A declared preference is no longer reported as a decode failure.** The line warning that a
  guest declaring any of the three bits would decode nothing fired on every ordinary connection;
  in one live session it warned about a guest that then streamed four hundred pictures without a
  fault.

## 2026-08-31 - Full chroma, measured against its source rather than looked at

### Fixed
- **The reconstruction pool was allocated in a layout the runtime chose.** A runtime format
  is a family and not a layout: at full chroma it covers a packed member and a planar one,
  and which one a runtime picks for a pool it allocates is its own decision. The source
  handed to the encoder is the packed one the conversion writes, so the device reconstructed
  into one layout and predicted from it as another. Nothing refused it -- the surfaces were
  created, the encode succeeded, the stream decoded without an error -- and it cost every
  predicted picture while the intra picture, which references nothing, came out right.
  Naming the layout on the pool fixes it: **86 dB on the refresh then 96, 96, 95, 93 and
  flat**, against 86 then 14 and settling near 12.
- **The packed surface is the coded size, not the visible one.** A picture whose height is
  not a multiple of the coding alignment is coded taller than it is shown, and the encoder
  reads every coded row out of the surface it was handed. It cost the colour and only the
  colour: one packed word carries all three components, so the luma of the rows past the end
  is cropped and never seen, while the reference the next picture predicts from is wrong at
  the top and the error is added to itself once a picture -- the first row's colour doubling,
  102 to 204 to saturated, spreading a few rows further with every predicted picture. Four
  hundred live pictures of a still desktop read 255 at the top row from the first predicted
  picture onward; after, 136 to 139 on every row of every picture. The stream is also
  **510 KB where it was 7.0 MB**, because the bits were going on coding the colour as it
  exploded. The coding alignment moves out of the parameter-set writer as `coded_size`,
  because the surface has to be allocated at it and only that writer knew it.
- **The range extensions profile names its constraint flags.** The forty-three bits after
  the frame-only flag are reserved under Main and Main 10, where zero is the only legal
  value, and are the constraint flags on the range extensions profile -- where the profile a
  decoder resolves is the one they name rather than the number in the profile field. Left
  clear, a full-chroma stream claimed a profile that does not exist in the table. A lenient
  decoder reads the field instead and carries on, which is why an outside decoder reported
  the right profile and the fault was invisible to it. Checked by parsing this encoder's own
  output against a second encoder's on the same device, which now agree field for field at
  both depths.
- **The shared-picture ring is lent at the encoder's depth.** The third interface builds its
  own pictures and lends them to the conversion, through a descriptor that was built with an
  eight-bit shorthand whatever depth the session had settled on. Nothing downstream reads the
  depth from anywhere else, so a granted ten-bit session converted with the eight-bit range
  constants and quantised against 255 into the low eight bits of a sixteen-bit sample while
  the encoder was built for ten. The shorthand is gone with it: naming the depth is now the
  only way to build the descriptor.
- **A two-plane frame is refused by a full-chroma session.** The vendor backend's upload is
  shaped for half-resolution chroma whatever the session codes, so subsampled bytes landed in
  the top of a pool allocated and registered for three full planes. Refused rather than
  widened, because unlike the depth there is nothing to widen -- the frame type carries two
  planes and full chroma needs three.
- **The chroma enumeration reaches the generated header.** The status structure has carried
  a chroma field since full chroma was negotiated, documented as one of `lowlat_chroma`, and
  the header defined no such enumeration: nothing references it by type, deliberately, so the
  generator has to be told to export it by name and was not. The drift gate could not see it,
  because it regenerates and compares and both sides were missing the same thing.

### Changed
- **The third interface reports that it codes no full chroma.** It never did -- every profile
  it builds names half-resolution chroma -- but the capability was implicit, and a stream that
  had settled on full chroma found out three steps later where the pipeline refuses to pair.
  A refusal that late is a display that fails to open, which ends every guest on the stream;
  now the stream passes over the backend before a device is asked and continues on one that
  can code it.

### Learned
- **The check that passed this path was one 128x128 picture of uniform white.** Flat colour
  makes every row length describe the plane correctly, one workgroup covers the extent, and a
  lone intra picture predicts nothing, so no size, layout or reference fault can show. The
  import test now uses a real size over a run with chroma detail at the pixel, keeps every
  fed surface beside the stream for a decoder comparison, and carries the knobs that
  separate the causes: the subsampled layout through the identical path as the control, the
  picture held still, and every picture refreshed. Held still is what named the second fault
  -- a predicted picture identical to its reference carries neither motion nor residual, so
  a decoder can only show its own reconstruction, and it still collapsed.
- **Four faults of one shape in this phase, three of them here.** A size or a layout known in
  one place and not another, refused nowhere, decoding without an error. The three found here
  were the first where the wrong place was a surface this code allocated rather than a set it
  wrote, and the last of them was invisible in luma while destroying the colour.

## 2026-08-30 - Full chroma is negotiated, gated and live

### Measured
- **The whole phase gate is green.** The chroma axis rides beside the depth
axis end to
  end -- configuration, reinitialization, the status -- and the offer is gated
on a census
  over every encoder the host could select: a machine with one part that
cannot code full
  chroma refuses it with the part named, because a later output move onto that
part would
  end the session rather than degrade. The rig is that machine, and the
refusal is verified
  by forcing it; the preferred-third-encoder refusal is a committed test.
- **The live overlapped loop reports the cost the serialized probe could
not**: 2560x1440 at
  full frame rate on the vendor encoder, twenty seconds a run, the host stage
sum reads
  4.489 ms against 4.116 at eight bits and 4.648 ms against 4.198 at ten --
  full chroma costs about ten percent of the host path at either depth, with
the
  conversion's share under 0.1 ms.
- **The live 4:4:4 stream decodes through two decoder families** at both
depths: the
  software family and the open stack's hardware one each read `Rext /
yuv444p` and `Rext /
  yuv444p10le` from the vendor encoder's output without an error.

## 2026-08-30 - The open backend codes Main444 and Main444_10

### Measured
- **Both depths encode and decode on the open backend, with the pixels checked,
  not just the
  headers.** An outside decoder reads `Rext / yuv444p` and `Rext / yuv444p10le`
from both the
  self-encode path and the packed-import path, and the decoded values land on th
e reference:
  the eight-bit import reads 235/128/128 from a white source, the ten-bit one 94
0/512/512.
  The synthetic ten-bit path decodes at exactly four times its eight-bit twin, s
o the upload
  scale and the surface depth agree.
- **The packed ten-bit word is the one the importer documents**: X, red differen
ce, luma, blue
  difference at 2:10:10:10. The first composition used a different order and a
  4:2:2-shaped four-character code that the driver accepted anyway, and the stre
am decoded
  without an error to a plausible wrong picture; the decoded-pixel comparison ca
ught it, and
  the reference test now pins the corrected composition at both depths.
- **The two recorded low-power traps hold on the full-chroma path.** The set wri
ter declares
  the range-extensions profile only when full chroma is asked, the transform tre
e the device
  actually codes stays the declared one, and the re-run of the sets test passes
at both
  depths with the chroma knob on.

## 2026-08-30 - The conversion now has one body per 4:4:4 layout

### Measured
- **The packed full-chroma body landed beside the planar one**, still one shader file and one
  set of colour rules: AYUV at eight bits, Y410 at ten, composed word by word through a
  dedicated integer binding, with the byte orders pinned by a committed reference test at both
  depths. The fallback tier compiles the same source untouched, so nothing drifted.

## 2026-08-30 - The vendor interface codes 4:4:4 on the live path

### Measured
- **The conversion gained its first 4:4:4 body.** The shader is still one file: the
  full-chroma conversion is a second entry in it, compiled to its own blob with a define that
  picks the wrapper, so the colour rules and the summary stay in one place. It lands on the
  reference at both depths in the committed test.
- **`pipeline-probe` walks the whole path at 4:4:4.** A chroma knob makes it capture, convert
  into three full-resolution planes, export, import into the vendor's runtime and register,
  and an outside decoder reads `Rext / yuv444p` and `Rext / yuv444p10le` from the 2560x1440
  output. The 4:2:0 run beside it still decodes, so the renumbered descriptor layout changed
  nothing on the ordinary path.

## 2026-08-30 - Phase 11.6 is written, and 4:4:4 is measured at both depths

### Measured
- **The vendor interface at ten bits.** `colour-cost-probe` gained a depth knob: on identical
  content, 4:4:4 reads **1.86x the bytes** against 4:2:0 at ten bits (1.39x at eight), with
  the dumps verified by an outside decoder as `Rext / yuv444p10le` against
  `Main 10 / yuv420p10le`. The serialized encode-time ratio at ten bits is not quotable --
  two semantically identical probe shapes read 1.24x and 2.1x, each stable -- and the live
  overlapped loop is the measurement that will settle it.
- **What the open stack wants as a 4:4:4 surface**, asked of the driver with a new ignored
  probe test rather than read off a matrix: packed **AYUV or XYUV at eight bits, Y410 at
  ten**, through the low-power entry point only, importable over DRM prime. The 4:2:0 answers
  come from the same call as a cross-check.
- **The third interface has no device to serve 4:4:4**: it refuses on one vendor, offers no
  encode queue on another, and on the third the vendor interface is already the better
  encoder.
- **The encoder-engine count is read, not remembered.** The vendor backend's capabilities now
  report how many engines a part carries, and the probe prints it; the card here answers one,
  which closes the split-encode question for this hardware.

### Planned
- **Phase 11.6** lands in the impl plan, unchecked, with the conversion shapes settled: one
  body per layout -- three planar planes for the vendor interface, one packed plane for the
  open stack -- each keeping the depth uniform and sharing the colour rules. The offer stays
  gated on every encoder the host could select (D11), and 4:4:4 remains out of v1 on
  coverage, not cost.

## 2026-08-30 - Ten-bit is v1 on HEVC, 4:4:4 is out, and both were measured first

### Decided
- **Ten-bit colour enters v1 on HEVC** and gets its own phase (11.5). The display already hands
  the conversion ten bits for the ordinary desktop and the conversion discards them at the
  write, so this recovers a loss rather than adding a feature. **Negotiated, not configured**:
  a guest declares the depth, the consensus across seated guests decides, and a session runs
  eight-bit until one asks. No host setting and no new configuration field.
- **4:4:4 is out**, with the cost recorded so the question is not re-opened from intuition:
  **0.22 ms a picture (1.09x) and 1.39x the bytes**, measured at 1080p over 2000 pictures on
  the vendor backend with identical content both ways. What settles it is coverage rather than
  cost -- one of the three encoders produces no 4:4:4 at any depth, and since the encoder
  follows the display, a host that offered it and then had its captured output moved to that
  device would have to end the session rather than degrade.

### Measured
- **The colour matrix, per part, through all three interfaces.** Ten-bit 4:2:0 is universal
  among parts that can host at all, including on the interface where the conversion writes the
  encoder's own picture -- that arrangement survives the depth change, which was the open
  question. 4:4:4 is absent from one vendor in both directions.
- **H.264 above 8-bit 4:2:0 does not exist to be used**, established four independent ways: no
  profile on the open stack, an outright refusal from the vendor encoder, no way to name one in
  the third interface's headers at all, and a part that will encode H.264 4:4:4 refusing to
  decode it on the same chip.
- Two probes are committed and reproduce all of it: `colour-profile-probe` asks each interface
  what colour it will encode and whether a shader may still write the picture; `colour-cost-probe`
  measures one chroma layout against another and **dumps both streams so an outside decoder can
  say what they really were** -- two runs silently coding the same chroma would otherwise
  produce a believable comparison of nothing.

### Corrected
- **A quoted figure of "4:4:4 triples encode time" is withdrawn.** It came from a platform where
  4:4:4 also loses encode overlap, because the encoder there reads the capture's own staging
  surface. Overlap here comes from a per-slot ring and is unaffected by the input format, and
  the measured cost is 1.09x.
- **"4:4:4 is a branch in the existing conversion shader" is withdrawn.** That reasoning came
  from the decode direction, where a sampler hides subsampling and the layout is a texture
  dimension. Writing is not symmetric: the two chroma layouts differ in kind rather than in
  size, so it needs its own compiled variant exactly as depth does.
- **The video header's depth bit stops being "never set".** The rule that mattered was always
  that the bit must describe the pixels, not that it must be clear; a receiver builds its
  decoder from it before parsing anything, so a bit disagreeing with the stream fails every
  picture whichever way it disagrees.

### Found
- **The host parses a peer's disconnect status and throws it away.** A guest leaving because it
  could not decode is currently indistinguishable from one that closed its window, which is
  exactly the failure ten-bit can cause and the only place it is reportable. Fixed as an item
  in phase 11.5 rather than separately, because that is what makes it load-bearing.

### Changed
- `lowlat_host_status` gains the **live** codec, chroma and depth, read from the running encoder
  rather than the configuration, because a guest's request moves them mid-session. Enumerations
  where the axis can grow, a flag where it cannot.
- The set of capabilities a pipeline cannot emit stops being a constant and becomes a function
  of the encoder actually built, so a refusal can name the backend that refused.
- The vendor backend carries a chroma setting used by the probe alone, default unchanged, plus
  a 4:4:4 capability query. It ships default-off so the measurement stays reproducible against
  future drivers.


## The controller's trajectory is measured, beside its candidates

**A rate-controlled loop was being changed on argument.** The simulator now
drives a session over a scripted link with the sender offering frames at the
rate the controller lands on, so the window is the path's answer to the rate
and nothing else; the incumbent and the two candidate predicates -- an
explicit loss rate, and a peak tracker fed delivered bytes instead of
offered -- run over identical seeded traffic, with the rate reported in
tenths. The link also carries an optional byte budget, a policer rather than
a queue, because a loss-only profile cannot show the case the candidates are
aimed at and a queued model under a rate-following sender never converges.
The congested half of the controller's tick split into a `cut` so a
candidate predicate runs through the same arithmetic. First picture: under
pure loss the incumbent's cuts come from the timeout's resends going stale
rather than from any peer report; under an 8 Mibit/s cap the incumbent
settles at 8.3, the loss-rate candidate at 7.2 with fewer cuts, and the
goodput-fed peak at 6.9 with the fewest. Nothing actuates anywhere else; the
candidates earn adoption from this picture or not at all.

## The transport counts what the path did, beside what it was asked

**The numbers a host steers by said nothing about delivery.** The byte count
a stream's throughput is read from includes retransmissions by design, so
what climbed under loss was the offered load; a negative acknowledgement
fired the fast retransmission and reached no counter; the round-trip
estimate had no recent minimum to read a building queue against; and an
acknowledgement silence -- the earliest signal a return path has stopped --
was not timestamped at all. The send rings now count delivered payload bytes
beside offered ones and resends by cause (the peer reported the gap, or the
timeout found it), the session keeps a windowed minimum round trip and the
arrival time of the last acknowledgement, and the guest log line carries all
four beside the figures it already had. Telemetry only: nothing actuates on
any of them, and the wire and the controller are untouched.

## The acknowledgement cadence has two floors, not one

**Every accepted store was answered immediately**, so a video channel at full
rate produced one acknowledgement per fragment: hundreds of datagrams a
second, each one a receive, a decrypt and a send on the far side for nothing
the cumulative counts would not have carried within the floor anyway. The
cadence is two floors on one timestamp: a data-driven acknowledgement is
suppressed unless 10 ms have passed since the last one, leaving early only
when it carries a negative acknowledgement or the arriving fragment ends its
message, and the 30 ms timer is the keepalive, firing only when nothing else
has sent. Control and input messages are single fragments, so the second
bypass keeps the handshake and small messages at full speed. Watched red
first: a non-tail fragment inside the floor is now answered by nothing, a
gap or a message tail inside the floor still answers at once, and the
keepalive cadence is untouched.

## Translated-path checks wait for the readiness marker

**The readiness marker was recorded and read by nothing**, while the far
side of this exchange gates its own translated-path checks on it and checks
direct candidates immediately. A full-length check that reaches a
translator before the peer has sent anything outward is unsolicited traffic
that can commit a state entry whose reply tuple is exactly the one the
peer's punch then needs -- the poisoning the namespace fixtures' own guard
comment describes. The engine now holds checks toward reflexive and
unverified translated-path candidates until the marker arrives, forwarded
from the seam as readiness rather than as the arbitrary address that rides
on it; direct candidates and the mapping probe never wait, a gated
candidate does not arm the wakeup timer, and a peer that never sends the
marker still establishes through the checks it sends us. A failed punch
also says which typed failure it was in the log now, because a probe
timeout is the one outcome that justifies escalating and a missing
candidate list is a signaling gap, not a network one.

## A lying emission length is refused, not copied

**The send batch bounded a committed length against the whole staging
buffer while its restart copy spans that length from the current offset**,
so an emission that claimed more than the stage had handed out read past
the buffer and panicked on the send path. Bounded against the actual room
now; watched panicking first with a sixty-three kibibyte stage and a
two-kilobyte lie.

## The candidate model carries what the exchange carries

**The boundary collapsed the exchange's two candidate markings into one**,
and a capture of a live multi-client session showed all three of their
combinations in real traffic: lan (host addresses, and every IPv6 address
-- no translation to negotiate on that family, however the address was
found), server-reflexive, and neither -- a peer's public address at its
local port, a translated-path guess no server verified. The candidate
struct and the outbound candidate event now carry both flags; the boundary
decides the marking (IPv6 goes out lan whichever probe discovered it, so a
peer checks it at once and keeps its one path-opening probe for a
translated path) and applications relay both directions verbatim. The
engine models the third class alongside the other two: checked like
anything else, never the probe's target. Two stale claims in the
connectivity document fell to the same capture and are corrected in place,
and the readiness placeholder this implementation sends was observed
verbatim from a stock peer.

## An answer of any latency inside the window matches

**A candidate and a server held one transaction identifier, overwritten by
each re-check**, so an answer slower than the 500 ms cadence always matched
an already-replaced identifier and was discarded as redundant: a path whose
round trip exceeds the cadence failed all fifteen checks deterministically,
the answer forever one identifier behind. Every identifier is now kept for
the life of the attempt, per target, in storage fixed by what the window's
budget allows, and freed with the attempt. Watched red first from both
sides: a candidate's slow answer establishing, and a server's slow report
teaching.

## The probe waits for the candidate it exists for

**The one path-opening probe went to whichever candidate arrived first**,
and the document showed a probe per candidate; both were wrong. The probe
is once per attempt and its target is the peer's server-reflexive candidate
alone -- the path that crosses translation, the only mapping worth opening
ahead of a full-length check -- so a directly routable candidate never draws
it, and the latch waits for a reflexive candidate to exist rather than
spending itself on the first arrival. Candidates now carry the distinction
from the application's signaling through the boundary (`reflexive` on the
candidate struct, in what was a reserved byte; zero is safe and merely
forgoes the early probe), 03 s5's pseudocode is corrected in place, and all
seven namespace topologies still establish or refuse exactly as specified.

## Only a global unicast v6 source is offered

**The probed IPv6 host candidate excluded only loopback and the unspecified
address**, while 03 s3 has always required a globally routable one. On a
network built on unique-local addressing the routing table answers the probe
with a ULA -- routable here, invisible everywhere else -- and a link-local
answer would need a scope the candidate cannot carry; either way the peer
spends part of a bounded check budget on an address that cannot answer. The
filter now requires global unicast, as its own predicate with the decision
table written out in a test. The validated v6 discovery is the reflexive
path, which needs no filter by construction: a server that answered over v6
proves the route, and every configured server name resolves to one address
per family already. The daemon's default server list now names two operators
on separate infrastructure -- two answers is what tells a symmetric
translator from an endpoint-independent one, one outage no longer costs
every reflexive candidate, and two names by two families fills exactly the
four server slots the engine holds.

## A transient refusal no longer costs offload for the session

**One failed offload send disabled segmentation for the rest of the run,
whatever the failure was.** A full send buffer in the middle of a keyframe
burst -- the exact load segmentation exists for -- counted the same as a
kernel that cannot segment at all, and the session paid a syscall per
datagram forever after, on one warning line. The latch now fires only on the
capability errors, written out as a closed set with transient as the
default; anything about the moment (a full buffer, an interrupt, a policy or
a route refusing the destination) falls back for that batch alone, and the
per-datagram sends it falls back to are counted by the existing refusal
accounting. The join bound also closes at what one send may carry (one
maximal UDP payload) rather than at the staging buffer, which is
twenty-nine bytes larger: an exact-fit batch of kibibyte segments used to
reach the kernel only to be refused whole -- and that refusal then killed
offload too. Both halves watched red first: a policy-refused burst kept
offload where it used to lose it, and the sixty-fourth kibibyte datagram now
starts a new batch instead of poisoning the one it filled.

## The answer leaves from the address it was asked at

**Packet information was enabled at the socket and never consumed**, so every
reply left from whatever source the routing table picked. On a host with
several addresses -- the exact case enumerating host candidates exists for --
a check probing the second address was answered from the first: unsolicited
traffic to the peer's filtering translator, which drops it, so that
candidate could never complete a check. Receive now reports the address each
datagram arrived at; a binding answer leaves from exactly that address; and
the address the winning answer arrived at is latched with the path and
claimed on every datagram for the session's life, so a routing change cannot
move the source out from under the peer's filter mid-stream. The claim rides
the offloaded send path too, and only names the source -- the interface
choice stays with the routing table. A seventh namespace fixture (multihome)
proves it end to end: the probing side sits behind a port restricted
translator, so the kernel itself drops an answer from the wrong address and
the punch only completes when the pin is real -- watched failing with the
pin disabled before it was trusted.

## The pass runs on the post-wait clock

**The shell read its clock once per pass, before the wait, and stamped
everything after the wait with it.** A pass woken by its own deadline saw the
deadline as not yet due, emitted nothing, and paid a second wake one clamped
minimum later -- every idle-path deadline cost two wakes and fired a pass late
-- and an acknowledgement arriving mid-wait was stamped before it arrived, so
round-trip samples read short by up to a full wait and fed the retransmission
clock noise. The wait is now armed from one reading and the pass runs on a
second, taken as the wait returns; the shell owns the clock outright and hands
the pass's reading back, so its caller times the rest of the pass with the
same value. The poll timeout also rounds up rather than truncating, because a
fractional wait rounded down wakes just before the deadline it was armed for
-- the same two-wake pattern by another route. The idle wake-accounting test
now runs on real time over an established path, where it fails against either
half of the defect; it previously stepped a synthetic clock by exactly the
cadence, which is the one drive pattern that cannot see them.

## The vestigial controller

**The session no longer carries a second rate controller.** It ticked at poll
cadence with a hardcoded zero throughput, summed pressure across every
channel, and its output was read by nobody -- the live control is the
per-guest controller fed per frame with the video channel's real samples. A
duplicate that is wrong on every input is a trap for whoever finds it first.

## The send window holds to the shallow ring until the peer is known

**The send window may not exceed the peer's ring depth, and that depth is not
a constant.** The oldest generation carries 1500 slots per channel where
current ones carry 4000, and the window was bounded by the host's own storage
instead -- so against a shallow peer it could run onto slots the peer had not
delivered from, a wrap that looks like the peer losing fragments it already
took. The window now starts at the smallest ring in circulation and opens to
the deep ring once the peer reports the full channel count in a group
acknowledgement, which is its generation's own statement and arrives during
the control handshake, before any media is under load. A peer reporting fewer
channels is the older generation and the floor stands.

## The legacy cipher path

**An offer without a media key takes the 128-bit mode, keyed from the host's
fingerprint.** The field does not exist for that peer generation, so its
absence is the selection -- exactly what the attempt info always documented
and the implementation never honored: every session was keyed 256-bit
regardless, so a peer of that generation could never establish. The material
decoder now takes the cipher's key length (the nonce prefix follows the key,
so its offset moves with it), the guest session is built with the attempt's
own cipher, and a legacy answer carries no media key at all.

## Three small guards

- **The counter stops at the sequence space.** The envelope's counter field is
  two bytes of epoch and six of sequence number, so the usable space is 48
  bits; the sealer now refuses the first value past it rather than running
  into bits peers refuse. Nine centuries away at ten thousand packets a
  second, and stated in code because a counter that wrapped would reuse a
  nonce.
- **A stall is said once.** The 60-second soft liveness state was computed and
  observed by nothing; the guest loop now logs it once per transition, which
  is the line a live run reads backwards from a hard failure.
- **A zero kick reason is refused at the seam** as well as at the public
  boundary. A peer carries on through a zero status, so a kick carrying one
  ends nobody while reporting that it worked.

## One unit on the control path

**The rate control path runs in mebibits per second; decimal megabits exist
only at the boundary.** The throughput sample, the sound cost and the
controller's tuning constants all divide by 2^20, but the configured rate
entered undivided and the actuator multiplied by 10^6 -- the budget ran 4.66
percent high and the encoder was driven the same amount low. The
configuration, the live change and the reported per-guest bitrate speak
decimal megabits and convert once at the boundary. The delivery gate's
ceiling steps stay on the boundary scale, so the documented thresholds keep
their meaning.

## The acknowledgement path, corrected in three places

- **A keepalive frees windows and nothing else.** Its trigger field is zeros by
  construction, not a name; read as an acknowledgement it cleared the fragment
  at sequence zero of channel zero while that fragment was in flight, and
  fabricated a round-trip sample from its age. A lost first control fragment
  was never retransmitted and the channel wedged until the delivery deadline.
  The cumulative counts still apply.
- **The group acknowledgement names the accepted store.** The trigger was
  stamped from the last data arrival on any channel, before the ring was even
  consulted, and the negative bit was a gap on any ring. An acknowledgement
  could therefore name a fragment whose store was refused -- which the peer
  clears and never retransmits, a permanent gap -- and a gap on one channel
  could fast-retransmit another's window. The trigger is now captured at the
  accepted store; the negative bit is the storing channel's own gap, with a
  reorder of two or less tolerated; a refused store is counted per kind
  (`rx_dup`, `rx_oow`, `rx_big` on the guest line) and acknowledged by
  nothing. A pending negative is not displaced by a later clean arrival
  before the acknowledgement leaves.
- **A control message up to the protocol ceiling is taken.** The take buffer
  stopped at 64 KiB against the mebibyte the protocol permits, and a take that
  does not fit ends the attempt, so a peer sending a legal 100 KiB body killed
  its own session. The buffer is now the ceiling plus a header, sized once at
  guest spawn; only a message past the protocol ceiling remains terminal.

Each carries a regression test that was watched to fail first.

## Three peer sizes that were never one size

**`docs/01-protocol.md` corrected in three places.** The document treated a
peer's ring depth, its slot payload capacity and its receive buffer as protocol
constants. They are none of them constants; each peer generation picks its own,
and the three in circulation disagree on every one.

- **Ring depth is 1500 to 4000, not 4000.** The oldest generation runs four
  channels of 1500 slots where the current two run nineteen of 4000. The safe
  send window against an unidentified peer is therefore 1500. Nothing shipping
  is affected -- the outstanding fragment cap of 100 holds a conforming sender
  an order of magnitude below either -- but the bound was stated as a MUST and
  the MUST was wrong.
- **The newest generation receives 1229 bytes and no more**, exactly one
  default-sized datagram, against 2000 and 3000 for the other two. It does not
  test whether a read was truncated, so an oversized datagram is cut short,
  fails authentication and is counted as corrupt. That is indistinguishable
  from ordinary loss, which is why nothing ever surfaced it. **1229 is the only
  datagram size every peer accepts.**
- **The path probe is unchanged and still correct**: a probe is judged by
  whether it is acknowledged, so against a current peer the first step fails
  and the session stays at the floor, which is the intended outcome. What
  changes is the expectation -- probing buys nothing against a current client,
  and its failure is not a defect.
- **The group acknowledgement has no fixed size.** The entry count is the
  sender's channel count, so 23 bytes and 83 bytes are both valid and a decoder
  that requires either drops every acknowledgement the other generation sends.
  The constants table said 83.

Also recorded in §3: the envelope's counter sits in the record's epoch and
sequence-number positions, giving a **48-bit** space rather than 64, and a
sender must stop rather than wrap. Nine centuries away at ten thousand packets
a second, and stated because a wrapped counter reuses a nonce.

## One quality setting on the boundary

**`lowlat_quality` in the host configuration**, three values, settled when
hosting starts. An encoder has a dozen knobs and almost none are an
application's business; what an application wants to say is whether its guests
would rather wait less or look at more.

- **Zero is the low-latency end**, so a zeroed structure gets the sensible
  default rather than the middle of a range.
- **An unrecognised value is refused, not rounded.** Serving the nearest
  setting is how an application comes to believe it got what it asked for.
- **Two levers underneath, both already present**: the quantiser floor, which
  bounds how many bits a picture may spend and so its time on the wire, and the
  effort level, which is how far the encoder searches. Backends express what
  they can -- two of the three fix their effort when the session is created and
  take the floor alone.
- **Settled rather than live.** It is what the encoder is built with, and one
  encode serves every seat, so moving it under a running session would change
  the picture every guest is watching on one guest's behalf.
- **What a host reports back is what it asked for.** Nothing in any of these
  interfaces says whether a driver acted on either lever, and they differ: one
  takes the floor on H.264 and ignores it on H.265, on the same part. A host
  logs the setting and the derived levers once per stream; measuring coded
  bytes is the only way to learn what a device really did.

The daemon takes `--quality latency|balanced|quality`, named rather than
numbered, because a number there is a code somebody has to look up.

## The encoder was never told how hard to search

**Every picture carried a rate and a frame rate and nothing about effort**, so
each device ran at whatever it considers balanced -- a setting chosen for
transcoding a file rather than for a desktop somebody is waiting on. The
interface has a level for it and both devices measured here advertise a range
that was never read.

**Effort is not fidelity**, and the two are easy to conflate. A level says how
far the encoder searches -- motion range, sub-pixel refinement, how many modes
it tries -- not how coarsely it quantises. The bitrate is already what holds
fidelity up, so search the rate will not let the encoder spend is latency with
nothing to show for it.

- **Measured at 1080p, 500 pictures, against what each device does when
  nothing is sent.** A discrete part offering seven levels: 1.98 ms unsent,
  3.33 at the most thorough, 1.94 in the middle, 1.53 at the top. An
  integrated part offering thirty-two: 2.97 unsent, then 3.23, 3.51 and 2.98.
- **One implements the range and one does not.** The second's own default is
  already as quick as anything it offers, and the middle of its range is
  slower than doing nothing.
- **So the top of a device's own range is what is asked for**, which serves
  both without any knowledge of which device is which: half a millisecond on
  the one that implements it, neither gain nor loss on the one that does not.
- A device advertising no range is sent nothing, because a level it never
  offered is a configuration it did not agree to.

**What this is not.** It is not a quantiser floor, which is a different
control with the opposite shape -- a floor bounds how many bits a picture may
spend and so bounds its time on the wire, where this bounds how long the
encoder spends deciding. That one is not implemented and the rate control
buffer still carries a floor of zero.

## The wakeup poke was too small to wake anything fully

**The integrated device powers its compute block down between frames**, and a
trivial submission is sent ahead of the next present so the conversion that
follows runs warm. Both halves of how that was sized were wrong, and each hid
the other: a poke that recovers half the wakeup reads as a working poke, and a
lead that lands past the wake reads as a lead that does not matter.

- **The poke covered a 256th of the picture.** Swept against 0.43 ms warm and
  1.95 ms with no poke at all: a sixteenth of each axis leaves the conversion
  at 0.93 ms, a quarter of each axis reaches 0.44 but keeps a 1.09 ms tail,
  and only a whole-picture poke holds the median and the tail together, at
  0.43 and 0.55.
- **The lead only matters once the poke is large enough that it can.** At full
  size the conversion after it costs 0.43 ms at half a millisecond of lead,
  0.44 at one, 0.99 at two and 2.04 at three -- the last being the same as
  never poking.
- **Neither constant does anything alone.** Moving the lead by itself was
  tried first, and measured as no change both live and on the bench, which is
  what sent the search to the other half.
- **Live, integrated head at 1080p**: the conversion stage reads 0.54 p50
  where it read 1.00, and the figure a guest is told goes from about 4.0 ms to
  about 3.6. At 1440p the bench reads 1.18 to 0.70 against 0.64 warm.

The poke now costs a second conversion of device time per present. That is
spent in the window the loop is already blocked waiting for the vblank, so it
adds nothing to the latency it removes.

## The encoder ran on whichever device was numbered first

**The open backend named its device by a constant** while the choice of
backend already followed the display. On a machine with one video-capable
card the two agree and nothing shows. With two, which card is numbered first
is the order the kernel probed them in, so installing or moving a card
repoints the encoder at a device that did not draw the picture: it still
encodes, it crosses the bus every frame, and nothing in the log says which
device is doing the work.

**The node is taken from the display's own device now.** The constant remains
only for a host with no display to follow, and the device the encode runs on
is logged once per stream.

- **Measured on one head at 1080p, no code changing across the three**:
  4.47 ms guest-visible with one video-capable card, 5.5 to 6.0 ms once a
  second card took the first number and the encode landed on it, 4.0 ms with
  that card removed again.
- **The check asserts the pairing, not the number.** A test naming a
  particular node passes on any single-card machine and verifies nothing;
  this one requires the render node and the display node to resolve to the
  same device, and that no two devices are handed the same node.
- **The wait between a submit and the collect costs nothing**, which closes a
  latency item this changelog's previous entry left open. The device begins
  the picture when it is submitted, so a delay before the collect shortens
  the wait by exactly itself and leaves the whole span unchanged -- measured
  on three devices and both codecs. The gap that does cost is one taken
  before the submit, on a device that powers its encode block down between
  pictures.

## The open encoder's collect waited on the wrong object

**Encode latency ran about twice what the hardware does**, and it was the
collect, not the encoder. The collect synchronised on the coded buffer with a
zero timeout and read the timeout as "not done yet". That buffer's completion
signal lags the actual encode by milliseconds on every open-stack driver
measured, so a finished picture was reported long after it finished.

**The surface is what says the encode is done**, and it is what the reference
encoder waits on. The collect now blocks on the surface synchronise, which is
the encode time itself.

- **Measured on both cards, 1080p HEVC, registered path**: the Intel
  low-power path reads 7.5 ms against the buffer probe and 2.1 ms against
  the surface; the other card 10.7 ms against 3.0 ms. The reference encoder
  on the same device reads 3.2 ms.
- **A picture in flight costs the wait either way.** Against a busy encoder
  there is nothing the loop could usefully spend the gap on, so the probe
  bought responsiveness it could not spend.
- The coded-buffer symbol is gone from the loaded runtime; the surface
  synchronise exists in every version this backend runs on.

## HEVC predicted pictures drifted into a ghost, on the low-power path only

**A live HEVC stream decodes into a ghost of earlier content** on the
low-power entry point: the first picture is right and every one after is
worse, until the moving parts of the picture smear and tear, with no
decode error anywhere. The same stream on the other card decodes
exactly, which is what made it look like a driver fault rather than one
of our own.

**The picture set declared the quantiser delta at the top of the block
tree only.** `diff_cu_qp_delta_depth` was zero, which tells a decoder to
read a quantiser delta at the 64x64 block and nowhere finer. The device
quantises down to the smallest coding block regardless, so every decoder
rebuilt each picture at a coarser quantiser than the encoder had
predicted from. The difference is small for one picture and compounds
across a run of predicted pictures.

- **The device's own granularity is what the set now carries.** The
  depth is the difference between the coding tree block and the smallest
  coding block, written in both the packed set and the picture parameter
  buffer, so the decoder's quantiser map and the encoder's match.
- **The other card never showed it because it rewrites the set** to
  match what it codes; the low-power driver writes exactly the bytes it
  is handed, so a disagreement that was always wrong is only visible
  there. The same shape as the two faults above it.
- **Found by a pixel comparison over a run, not by a decode-error
  count.** The stream decoded cleanly at every stage of being wrong: the
  drift probe reads 42 dB at the sixtieth picture against 99 once fixed.
  Named byte-level test on the picture set, watched to fail.

## Two faults in one picture, each hiding the other

**H.264 encoded, returned plausible bytes, and decoded to flat grey** on
the low-power path -- the entropy decoder lost synchronisation on the
very first macroblock of the first picture and never recovered. HEVC on
the same card was clean throughout, which is what made it look like a
codec-specific driver problem rather than two of our own mistakes.

**A refresh period of zero is not "no period".** One driver reads it that
way; another does not. The interface has no spelling for "never", so the
period is now longer than any session will last, which both read alike.

**And the picture parameter buffer named a tool the parameter set
denied.** The device was told the eight-by-eight transform was available
while the set written for it stopped above the field that declares it --
and a set that omits that field declares, by inference, that the tool is
off. So the hardware coded with it and the decoder was told to expect
nothing of it. The set carries the field now, so the two agree and the
tool is kept rather than surrendered.

- **Neither is a device quirk and neither is guarded by one.** A
  parameter set that disagrees with the device it configures was always
  wrong. It never reached the wire because the driver in front of it
  rewrites the set to match what it actually coded; the other driver
  writes exactly the bytes it is handed, and that is the whole of the
  difference. **A second vendor is what turned a latent error into a
  visible one**, which is the argument for having one.
- **Each fix alone changed the error count and fixed nothing**, so six
  single-variable experiments came back negative against a configuration
  the other fault was still poisoning. The hypotheses were not wrong; the
  ground under them was. Where two faults overlap, a negative result
  means less than it looks like -- and the way out was to stop testing
  one variable against a broken baseline and compare the whole
  configuration against an encoder known to work on the same device.
- The headers were proven innocent first, three ways, and that held: the
  bytes handed to the driver appear in the stream unchanged, the slice
  header decodes field by field to exactly what it should be, and
  suppressing it so the driver writes its own changes nothing.
- Verified on both cards and both codecs, with the decoded picture
  checked to be a picture rather than concealment -- identical luma
  statistics from each. Then each fix was reverted on its own and watched
  to fail.

## An encoder that reported no encoder, on a card that has two

**The open backend asked for one entry point by name.** A device offers
the slice entry point, the low-power one, or both; newer discrete parts
of one vendor carry only the second, having dropped the shader-driven
encode path entirely. Against those the probe walked every profile the
driver listed, found none that answered on the entry point it knew, and
refused with "no encoder" -- naming a missing profile for what was a
missing entry point, on a card that encodes both codecs.

The probe takes the first of the two a profile offers, and the
capabilities carry which one answered, because everything downstream has
to name what they were read under. **The order is unchanged where a
device offers both**, so nothing already working changes: the shipped
measurements were all taken on the slice entry point and they still
describe what runs. Which one is better where both exist is a
measurement nobody has made.

- **A second card found two test assumptions, which is the point of
  having one.** The render node was a constant, so only whichever the
  loader numbered first could be measured at all, and the second card is
  exactly where a backend's assumptions get found out. And a surface
  identifier of zero was read as unallocated, which is one driver's
  numbering rather than the interface's rule -- an absent surface has its
  own sentinel, and the other driver numbers its pool from zero.
- **The H.264 fault this opened is closed below**, and the headers were
  innocent as the evidence said: the fault was in what the device was
  configured with.

## A frame larger than a guest's ceiling stopped deciding forever

**Connected, input working, nothing on screen**, and the only way out was
to switch displays. The host captured, converted and encoded throughout,
and every refresh counter read zero -- which is what named it, because a
guest waiting for a picture with no history behind it should have been
asking for one continuously.

The delivery mark was the largest frame of the session and **only ever
grew**. A guest waiting for a keyframe may only ask for one when it has
room for that mark, so a single frame above its ceiling meant it could
neither be admitted nor ask to be, for as long as the stream lived. A
coded refresh on a 2560x1440 output is enough at ten megabits, where the
ceiling is fifteen hundred fragments -- which is why it appeared on
switching to a larger screen, why it survived every reconnection, and why
rebuilding the stream under it cleared it.

**The mark now spans a window rather than a session**: two of two
seconds, so a size is remembered for between two and four and then stops
deciding. Measured in time and not in frames, because a still desktop
sends one picture a second and a window counted in frames would hold a
spike for ten minutes on exactly the stream a guest is most likely to be
joining. Named regression test, watched to fail.

- **What the counters could not say is what took longest to find.** There
  is a count for a keyframe refused for want of room and none for a guest
  that could not even ask, so the log said nothing at all rather than
  saying it repeatedly. The absence was the evidence in the end -- a
  joining guest and `sent=0 no_room=0 asked=0` together are impossible
  unless the request itself is being withheld.

## 11.9: the third encoder carries the other codec

**The encoder that shares the capture's device codes HEVC now**, where it
coded H.264 only. A stream asking for the other codec followed the display
instead -- and that is the codec a stock client negotiates, so the
preference knob did nothing for the client most likely to set it. The
profile, the capabilities, the three parameter sets, the picture and slice
descriptions, and the reference set a predicted picture carries inline are
all the codec's own. Verified on both devices under the validation layer,
300 pictures each, decoded in full outside the project; and through the
conversion writing the encoder's own ring, with the decoded pixels compared
against the source picture. 1080p costs 2.99 ms a picture on the integrated
device, which is what the other codec costs there.

**A live client stream ran on it the same day.** A stock client negotiated
the codec mid-session and the ring was rebuilt for it: about ninety frames
over six seconds at 1080p on the integrated head, nothing lost, nothing
stale, nothing refused, the guest reporting 4.1 to 4.4 ms an encode. The
client then moved the capture to the other card, where a copy would have to
stand between the conversion and the encode; the path refused it in one
logged line and let the display's own encoder take the stream, which is the
refusal behaviour exercised live rather than asserted. **A longer session
pinned to that head measured it**: 1080p, a client with motion, half the
frames reaching the encoder rather than being suppressed -- acquire 0.02 ms,
conversion 0.99, **encode 3.25 p50 against 4.36 at the ninety-ninth**, held
steady across a hundred and twenty seconds of reports. The conversion figure
is that head's compositor-fence cost and not the encoder's; the same client
on the other card converts in 0.16.

- **The log now names the encoder that took the stream.** The line naming a
  backend is printed before the third encoder is tried, so it names the one
  the display would have chosen; a refusal logged its reason and a success
  logged nothing, which left the shape of the display's registration as the
  only way to read which encoder served a live stream.

- **A set declares whole units of what the device says it accesses, not of
  the codec's smallest coding block.** The block is all the codec asks for,
  and a set declaring it decoded without a single error, reported the size
  it was asked for, and carried a picture whose every row was right except
  the last partial row of blocks. The device reads and writes whole units
  whatever the set says: one here accesses this codec 64x16 at a time where
  it accesses the other 16x16, which is why the other path's rounding to its
  own block size was enough and this one's was not. The conformance window
  carries the difference, as it already did there. Named regression test,
  watched to fail.
- **What found it was a pixel comparison, not a decode.** The stream decoded
  cleanly at every stage of being wrong. What said otherwise was the mean
  error against the source picture: twenty-five with a worst case of two
  hundred and thirty-nine while the bottom rows were wrong, against eleven
  once they were right -- which is what the other codec reads on the same
  path.
- **The codec's interface is enabled where a device advertises it and never
  required**, so a device that carries one codec keeps the encoder for it
  rather than losing the path entirely.
- **Both codecs' structures stand side by side in one recording** and the
  codec chooses which is chained. One recording per codec is two control
  flows to keep identical, and they would not stay identical.
- The device's own limits are read rather than assumed: the coding tree and
  transform sizes a set may declare, and the level it may name, come from
  what the device reports and are capped by it.

## 11.8: the third encoder streams to a live client

**A stock client and the predecessor's client both stream the third encoder
now** -- 60 fps, millisecond decode, zero loss -- after two defects only a
live decoder could surface. A refresh access unit opens with the parameter
sets, as on every other backend: the encode produces slices only, and a
decoder joining at a refresh without them reports a picture of no size at
all. And the collect is gated on the fence: the feedback query keeps the
previous submission's result until the next recording's reset executes on
the device, so an unguarded read collected instantly with stale bytes --
the dishonest collect one vendor's path is documented for, rebuilt here by
trusting the query. The impossible figure in the log, an encode time of
zero, is what named it.

- **The probe that should have caught both was measuring the wrong
  backend**: it named one unconditionally, which blocks the preference knob,
  so every "verified" run before the client was the open backend's. It
  follows the display now, dumps what the seat receives for an outside
  decoder to judge, and takes the codec from the environment.
- **A publish storm was seen three times and is not explained**: the loop
  fed a guest at thousands of frames a second with the window full and
  stale, one frame per client message. It has not recurred since, under
  identical and heavier load; the signature and the counters to catch it
  are recorded locally.
- **An idle keepalive pays the encode engine's wakeup on the integrated
  device** -- about 14 ms against 3.3 warm, codec-independent, the same
  power gating the conversion's poke already pays for one engine over. Not
  worth a fix: a still desktop has no viewer-visible latency and the first
  moving frame pays it once.

## 11.7: the third encoder reaches the stream, preferred by a knob

**`LOWLAT_VULKAN_ENCODE=1`, or the daemon's `--vulkan-encode`, prefers the
encoder that shares the capture's device.** Nothing reaches the boundary: the
boundary names meanings and this names a mechanism, the same rule that keeps
the conversion interface off it; the software encoder, when it lands, gets a
boundary field precisely because software-versus-hardware is a meaning. A
device that cannot serve the path -- an H.265 stream, no encode interface, a
copy standing between conversion and encode -- says why once and the stream
follows the display exactly as before; a device that can, and then fails
building, keeps its refusal. Verified through the real stream loop against
the live display: capture, conversion into the encoder's own ring, encode,
frames at a seat, with the idle path suppressing duplicates as on every
other backend.

- **The display pipeline gains the ring**: conversion targets that belong to
  the encoder, a registration that is the slot number, and an open that
  re-checks the node and size the ring was built against, because a display
  can move between the two calls.
- **The encoder carries the loop's trait**: predicted pictures through the
  written-slot path, a second in-flight picture refused as back pressure,
  the bytes path honestly unsupported.
- **The shared device is counted, not borrowed** (11.6): the display
  pipeline and the encoder each hold a clone of one underlying device, the
  last clone dropped releases it, and drop order between them stops
  mattering.

## 11.5: the conversion writes the encoder's ring


**The whole shared-device arrangement runs end to end**: an uploaded picture
is converted by the compute shader directly into the third encoder's own
slots, predicted pictures are encoded from them, and the decoded stream's
pixels match the source. Zero copies, zero validation messages.

- **A conversion target is named by its handles, not owned.** An owned
  allocation borrows itself; an encoder that lends its picture's planes
  builds the same reference from those handles. One two-plane image
  transitions once, not once per plane view.
- **The final layout is the reader's, paid by the writer.** A lent picture
  is handed over in the layout its encoder reads, in the conversion's own
  recording, so the encoder never touches a picture it does not own -- the
  written-picture entry point exists for exactly that, and the discard the
  ordinary entry performs on its first pass is what it must not do.
- **The pictures are shared between the writing and encoding families**, so
  no per-frame ownership transfer stands between the conversion and the
  encode.
- **The validation layer found a violation in the shipped conversion on the
  way**: the converter resets its one command buffer per submission, and its
  pool never carried the reset flag. Both drivers tolerate the violation
  silently, which is why it survived a live session; the pool carries the
  flag now.

## 11.4: a ring of source pictures on the third encoder

**The third encoder takes a ring of source slots**, fixed at build, where it
owned exactly one picture. One source serialises the pipeline -- nothing may
write the picture an encode in flight is reading -- and a ring restores the
discipline the other backends run under: the next picture is written while
the previous one encodes. The planes a conversion writes and the picture a
copy fills are now per slot, and a submit names the slot it encodes.
Verified on both devices with alternating slots, 300 pictures each, decoded
in full outside the project.

## 11.3: predicted pictures on the third encoder

**The third encoder codes predicted pictures now**, where every picture had
been a coded refresh and the keyframe request was discarded. A refresh is
coded on request and whenever there is nothing to predict from; everything
else predicts from the previous picture, and the collect reports the kind
honestly. Verified on both devices under the validation layer: 300 pictures,
exactly the two requested refreshes, the rest predicted, and the stream
decodes to the full count outside the project.

- **The reconstruction slots are layers of one image, never separate
  images.** The separate form is a capability, one implementation here does
  not report it, and programming it anyway sent the encode engine into
  unmapped memory and took the desktop down with it. The layered form works
  everywhere, which is also what the reference implementations fall back to.
- **Every scope names what stands in its slots.** The slot being written is
  opened inactive with its description chained all the same; the reference
  being read carries its own numbers in both the scope and the encode
  command.
- **The parameter sets come from the driver.** The bitstream carries slices
  only, so a stream opens with sets fetched from the session itself -- the
  driver is the authority on what it encodes against, which a hand-written
  copy cannot promise; an earlier backend's history says exactly how that
  goes wrong.
- The order count stays type 2, derived from the frame number -- the choice
  for a stream with no bidirectional pictures -- and the frame number wraps
  at the size the sequence set names while the derivation stays continuous.

## 9: capture (the conversion tier follows the device)

**Absent a name, the conversion interface follows the device**: the compute
interface where it exists, the GL fallback where it does not. The fallback
costs about a millisecond more per frame and reaches only the open encoder,
so it is a floor for old devices rather than a substitute: only the two
errors that mean "this device has no such interface" fall through, and any
other refusal keeps its reason instead of being masked by a slower tier.
Naming an interface (`--convert`, `LOWLAT_CONVERT`) pins it for measurement
exactly as before; the boundary still does not expose the knob, and a stream
started there follows the device. The tier chosen shows in the stream's own
log line either way. **The fallback arm is unexercised on this machine** --
both devices here carry the compute interface -- so its first honest test is
a device without one.

## 9: capture (the wakeup is paid by a poke)

**The open stack's conversion ran cold, and now it runs warm.** Measured with
a stock client before and after: the integrated device's convert stage was
2.35 ms, and captured-to-bitstream sat at 5.6 ms against 3.5 ms on the vendor
head. The 2 ms were not the encoder and not the display controller: the same
conversion costs 0.38 ms in a tight loop and 1.3 ms after a few milliseconds
of idle, with nothing else running. The integrated device powers its compute
block down between frames, and the first work after the gap pays the wakeup.
The stream now sends a partial-conversion poke a moment before the display's
next present, and the real conversion lands warm: **convert p50 0.41 ms,
captured-to-bitstream p50 3.7 ms** on the same head, vendor head unchanged.

- **The wakeup scales with the poke's work, up to a point.** One workgroup
  wakes half of it and a buffer fill wakes less than that; a sixteenth of the
  picture in each axis wakes it fully, which is a fraction of a percent of a
  frame. The figure is a named constant, measured rather than chosen, so a
  caller cannot drift from it.
- **The poke rides the vblank schedule.** The loop already knows when the
  next present is expected -- one observed period after the last event -- and
  sends the poke two milliseconds ahead of it, while it is waiting on the
  event anyway. A poke that lands late is a wasted few microseconds and
  corrects itself on the next event; a display without vblank events never
  gets one, and pays the wakeup once per tick as it always did.
- **The poke is the real pipeline, on purpose.** It writes a few blocks into
  a target the next conversion overwrites whole, and its digest is discarded;
  nothing in the frame path or the duplicate check sees it.
- **The wake curve is a probe now.** `cadence-probe` converts a pinned or
  live framebuffer at a chosen cadence with no encoder, which is what
  separated this cause from the encoder: the figure grew with the gap alone.

## 9: capture (the conversion leaves the acquire)

**The colour conversion no longer blocks the capture.** The acquire now
submits the conversion and returns; the loop collects the previous picture
while the device converts, then waits for the conversion on the far side. The
wait that used to sit inside the acquire stage is a stage of its own, and it
is normally already over when it is asked.

Measured through the stream loop with a real display, before and after, as
p50/p99 in milliseconds:

| | acquire before | acquire after | convert after |
|---|---|---|---|
| 2560x1440, 10-bit, vendor driver | 0.225 / 0.345 | 0.029 / 0.078 | 0.161 / 0.198 |
| 1920x1080, open stack | 1.79 / 2.47 | 0.034 / 0.091 | 2.35 / 2.78 |

The vendor head's acquire tail (max 0.74 ms) is gone from the frame path. The
open stack figure is the same total, now attributed: on the integrated device
the conversion genuinely waits for the encoder and the display controller it
shares memory with, and no placement of the submit changes that. The split is
what makes the two machines legible, and it removes one frame-path wait from
both.

- **The collect is bounded.** The conversion's fence orders behind the
  compositor's own in-flight render into the captured buffer, so it is not
  only this process's work: unbounded, it hands the loop's liveness -- and its
  teardown's -- to a display stack that may have stopped signalling. Past a
  hundred milliseconds the flight is left standing and the stream holds its
  last picture; a conversion that never finishes leaks its converter at
  teardown rather than hanging it.
- **Submit and collect, like the encoder.** The converter holds one fence and
  one command buffer; a submission in flight is refused rather than raced,
  and the collect waits only for work that was submitted before the loop's
  own collect, which is the whole point of the placement.
- **The per-frame driver churn came out with it.** The descriptor set is
  allocated once and rewritten per submission, the command buffer is reset
  and re-recorded, and the fence was already shared. What remains per frame
  is the view over the captured buffer, which names that buffer and so cannot
  be cached; the vendor head submits the conversion in 29 us.
- **The digest arrives with the collect.** The duplicate check moves one half
  a tick later, which is invisible: the decision it feeds is made on the same
  side of the submit as before. Suppression measured unchanged on a live
  stream: 590 of 600 frames on a still desktop.
- **The stage report grows a convert column**, and the stream log prints it
  beside the acquire it split from.

## 9: capture (the vblank paces the tick)

**The capture tick is phase-locked to the display's own present**, where the
display delivers vblank events: the frame clock caps the rate and the event
sets the phase, so the picture read is the one just presented rather than one
taken at an arbitrary moment inside a refresh, which is up to a frame interval
of avoidable age.

**It is not universal, and it is probed rather than assumed.** Measured on
both drivers on this machine: the open stack delivers the events (index zero,
ten milliseconds after the arm), and the proprietary NVIDIA driver refuses
the request outright with EOPNOTSUPP. A stream asks once at start - a refused
arm answers immediately, a working display answers within a refresh - and
falls back to the timer, which is exactly the pacing it had before. A display
whose vblanks stop while the picture is static (panel self-refresh) is
covered by a bound past the deadline, so it cannot hold the stream either.

- **The controller is named by index, not by handle.** The kernel numbers
  vblanks by the controller's position in the mode configuration, which is
  unrelated to the object identifier: the lit controller here is index zero
  while its handle is 79. The wrapper this project uses elsewhere cannot say
  either, so the arm is built from the raw type word. **The index rides in
  bits 1 to 5, above the relative flag**, and a named test holds the encoding:
  an index written into the low bits unshifted is not refused, it names the
  controller at half the value, which agrees with the right answer only at
  index zero -- the index this machine happens to scan out on.
- **The event is armed after the tick and consumed by the next.** One event
  per arm, so the arm is never doubled; a tick that fired on the bound leaves
  the arm standing, and the stream recovers the phase when the panel wakes.
- **The card descriptor is opened non-blocking**, and the loop polls it in
  its own wait rather than sleeping through the deadline; an empty queue is
  nothing rather than a wait.

## 9: capture (the second interface reaches the encoder)

**A session can now be streamed on either conversion interface, chosen by
name.** Both produce the same encoded stream from the same desktop, byte for
byte: 120 pictures, 95588 bytes, identical files.

- **Who allocates had to be inverted.** The first interface allocates the frame
  and lends each plane a view of it, which is what puts the colour plane exactly
  one luma plane in; the second can allocate nothing it is able to hand out. So
  the display device allocates one untiled region, the conversion imports it
  back as two planes at the offsets an encoder assumes, and the encoder imports
  that same descriptor. Three parties have to agree on where the colour plane
  starts, so the arithmetic is written once and all three read it. The device's
  own row length is not the width -- 2048 for a 1920-wide frame here -- so
  computing it from the width instead would have put the colour plane a tenth of
  a frame early.

- **The seam is an enum over the two halves, not a trait.** They are not
  interchangeable: only the first reaches both encoders, and hiding that behind
  one interface would hide the thing that decides which encoders a machine can
  use. Asking for the pairing that cannot work is refused at startup and says
  so, rather than being quietly served by the other interface.

- **Registration takes a descriptor and a layout** rather than a device and a
  frame, which is what lets both paths share it. A conversion target is generic
  now, because the second instantiation exists.

Selection is `--convert`, or the environment when the flag is absent. **Absent
means the first interface**, never whichever a machine happens to support.

The startup refusal also stopped attaching the device hint to every cause. It
had been asserting that a display and its encoder must share a device even when
the real reason was something else, which is a wrong cause stated with
confidence.

## 9: capture (a second conversion interface)

**The import and conversion now exist over the display stack's other
interface, chosen by name and never as a rescue.** It comes up on both drivers
on this machine, converts a picture byte for byte the same as the first one,
and computes the same summary.

- **It exists to be measured, not to rescue anything.** The requirements the
  first interface puts on a driver are newer than the ones here. A machine that
  refuses the first one says which part it is missing, and choosing the second
  automatically would replace that answer with a working pipeline of unknown
  provenance. Selection is by environment variable or by a name a caller
  parses, and a name that is neither is refused rather than quietly taken as
  the default.

- **One shader serves both.** The colour rules, the subsampling and the summary
  are what must not drift between them, so they are written once; what differs
  is nine lines of binding declarations behind a conditional. The compiled form
  is built with that conditional set and the text is handed to a driver with it
  unset, so neither can be changed without the other. Two locals had to be
  renamed: one driver's shading language reserves both names and the other
  compiler accepts them silently.

- **The check is that the two agree**, not that each looks right. The same
  picture goes through both and their summaries are compared, which is a
  comparison over every pixel either wrote. It was made to fail before it was
  trusted. Each interface is also checked against the transform computed from
  the definitions, on saturated colours rather than greys, since every luma
  matrix agrees on grey.

**The real framebuffer imports on both cards here**, which is the question the
backend exists to answer and the one an uploaded picture cannot reach. Between
them the two cards cover the cases that matter: one scans out ten bit under a
vendor tiling modifier at a pitch four times its width, the other eight bit and
untiled. The same shader converts both, and each result is a sharp desktop
rather than the diagonal smears a wrongly described tiling produces -- which is
the check, because an import described wrongly succeeds at every call and
returns a buffer of the right size.

**One difference between the interfaces is a trap rather than a detail.** The
first takes ownership of the descriptor it is handed; this one duplicates what
it needs and leaves it the caller's. Assuming either way round leaks a
descriptor a frame or closes one the driver still holds.

**Not yet seen: a capture that arrives as several buffers with differing
pitches.** One vendor's compression scheme does that, and neither card here is
in that state, so the multi-buffer half of the import is written and unexercised.

**Nothing is wired to an encoder yet, and that is where the two stop being
alike.** The first interface allocates the result itself and lends each plane a
view of it, so one descriptor leaves for either encoder. The second has the
driver allocate and does not say where, so handing those bytes on needs the
allocation to come from outside -- and the two encoders want different things
from it. That is the next piece.

## 9: capture (why a device is refused)

**A machine the capture path cannot run on now says which part it is missing.**
Three of the requirements were enforced by the driver rather than by us, so a
device that failed them reported a bare result code or, worse, the wrong cause
entirely.

- **A device that cannot say which display node it drives read as a display
  with nothing on it.** The node is matched against a property, and a driver
  that does not carry that property returns the same zeroes as a device driving
  a different node. Every device failing that way came out as "no device reports
  driving that display node", which sends the next person to look at the
  display. The two are now separated by counting the devices that answered at
  all, and only the second keeps that message.

- **Two device capabilities were requested without being asked for.** Naming an
  unsupported one at device creation is refused with a single result code
  covering the whole chain, so neither the extended storage formats the
  conversion writes through nor the two-plane image layout its target is built
  as could say it was the one missing. Both are queried first and refused by
  name.

Each of the three was made to fail before it was trusted: the first against a
driver on this machine that genuinely lacks the property, the other two by
inverting the test and watching the right name come back.

## 9: capture (duplicate suppression)

**A still desktop is sent once a second instead of sixty times.** The frame
rate on the wire was the display's own whatever was on it; it is now what
changed. Measured across one session as activity varied: 25.8 frames a second
on a quiet desktop, 58.6 on a busy one, **1.00 on a still one**, with the
stream thread down from 6.67 percent of a core to 1.78 and the wire from 0.16
Mbit/s to 0.03.

- **What was drawn decides, not which buffer it was drawn into.** The obvious
  key is the scanned-out buffer's identity, and it is wrong here: this
  compositor redraws in place rather than flipping on most frames, so keying on
  it would have discarded real frames on half to seven in ten of them. Measured
  three times against a display in use, every frame whose identity held steady
  had changed anyway.

- **The summary comes out of the conversion**, which already reads every pixel,
  so detecting a duplicate costs one small read rather than a second pass over
  the frame. Sixty-four invocations fold in shared memory and one atomic per
  group reaches device memory: about eight thousand a frame instead of half a
  million. Position is mixed in, because a sum and an exclusive-or are both
  blind to order and a picture that merely moved would otherwise match.

- **Every reason a duplicate is still owed is in one function**, because the
  failure it guards against is a screen that stops updating, and that is
  invisible to any test not looking for it: a refresh owed to a guest that
  joined or fell behind, a seat arriving or leaving, and a heartbeat. The
  heartbeat is not a cadence -- it is a bound on how long a mistake in that
  list can freeze a screen, and it is why the list being hand-written is
  survivable.

Confirmed on a live session: 590 of 600 frames suppressed, the ten that went
are exactly the heartbeat, no refreshes spent buying it, and the picture
updating the instant anything moved.

**What still runs every frame** is the display read and the conversion. Nothing
in the display interface announces a change, and the summary that detects one
is what the conversion produces, so the ioctl rate is unchanged at about four
hundred a second.

## 9: capture (idle cost)

**A host with a guest seated on an untouched desktop cost 6.67 percent of a
core and now costs 2.32.** Three changes, each measured before and after on
the same machine with the same guest.

- **One conversion fence, reset and reused.** It was created and destroyed per
  frame, which on one driver is two synchronous round trips to the card's own
  processor with a busy-poll attached to each. That was **0.45 ms of every
  conversion, 85 percent of the whole thing**, and three quarters of the
  acquire stage: p50 0.858 ms to 0.222. The other driver is unchanged, which is
  the point -- the two now cost the same shape.

  **The obvious test does not catch a missing reset.** A readback submitted
  after the conversion is ordered behind it on the same queue, so it hides the
  fault; the exposure is an encoder reading the image from elsewhere. The
  invariant is asserted at the submit instead, and the reuse path has a test of
  its own, which it did not have while every test converted exactly once.

- **The spin at the end of a sleep is 100 us, not 200.** At sixty landings a
  second the larger margin cost 0.92 percent of a core against 0.33, for
  landings that are the same to within a fraction of a microsecond at p50 and
  p95. What it looked like it was buying -- a controlled tail -- belongs to the
  scheduler: preemption puts p99 and the maximum in the same place at either
  margin, and at no margin at all. It cannot go much below 100, because the
  sleep overshoots by 45 to 55 us and a margin under that never runs.

- **The encoder is polled only while it holds something.** A pass with nothing
  in flight has nothing to collect, and asking anyway is a driver round trip
  for an answer that cannot have changed: **748 wakeups a second became 121**.
  A stopped encoder is still caught, because one that stops answering is one
  whose submissions never come back.

Pacing is untouched where it matters: the interval holds at 16.666 ms and an
uncapped stream still free-runs.

**What remains is the duplicate itself.** The frame rate is still exactly the
display's on a desktop nobody is touching, and the display re-read stays at
frame cadence because nothing yet knows the picture did not change.

## 9: capture (reopened for measurement)

**The stream now says how often it asks for a refresh, and why.** A refresh
costs a picture with no history behind it, so a stream sending them often
spends its rate on recovery rather than on content -- and nothing in the frame
rate or the encode time says so. The report carries a line per window:

```
stream: refresh over 600 frames sent=0 no_slot=0 too_large=0 no_room=0 \
        asked=0 reinit=0 starved=0
```

- **The causes are separated because they call for different answers.** A
  starved frame pool is back pressure, a refused room test is a peer that
  cannot keep up, and a reinitialization is neither. `starved` counts pool
  exhaustion whether or not a refresh was granted, because the throttle
  otherwise hides the pressure behind it.

- **`sent` is not the sum of the rest, deliberately.** Several causes landing
  in one frame interval produce one refresh, and the throttle refuses most of
  what is asked for, so `sent` is what reached the encoder and the others are
  what wanted to. **`reinit` is the one cause the throttle never sees**, which
  makes it the only one that can run away, and the only reason it has a column
  of its own.

The first thing it measured: seventeen consecutive windows across two encoder
backends and two displays, with a guest seated throughout, reported no refresh
at all. A frame rate pinned at exactly the display's own, on a desktop nobody
was touching, is not recovery traffic -- it is the loop having no way to know
the picture did not change.

## 10: audio (closed 2026-08-23)

**The gate is green, all six.** The long-run item passed well past its bar:
thirty minutes first, then **two hours of continuous streaming** with no
drift and nothing audible. That the source is the clock is what makes it
true -- there is no second clock on this side to drift against.

**Two defaults changed with it, both because a host that streams a
desktop streams its sound.**

- **Sound is captured, with nothing to turn it off.** The daemon's
  opt-out is gone: there was no reason to run a host without sound, and
  a machine that has no sound server already says so once and streams
  anyway -- which is the same answer switching it off would have given.
  The boundary keeps its switch, because an application embedding this
  library may have reasons a daemon does not.

- **The speakers at the desk are silenced by default**, with
  `--no-host-mute` to keep them. Somebody hosting their own machine is
  in the room with it, and hearing the session played back at them is
  the surprising default rather than the quiet one. The tap is ahead of
  the mute wherever the device allows it, so a guest hears everything
  either way -- and on a device where it would not, the host declines
  and says so rather than silencing every guest.

**The guest microphone**, off by default, written and not yet heard from
a real peer.

- **Accepting it and announcing it are one switch.** A peer sends no
  microphone audio until it is told the host will take it: told nothing
  it keeps its own microphone muted, however it is configured itself. So
  a host that merely listened would receive silence and look broken from
  both ends, and the setting that decodes is the same setting that says
  so on the wire -- set it and every connected peer is told, clear it and
  they are told to stop.

- **It arrives on the control channel, not the audio one.** Sound to a
  guest and sound from one share nothing but a rate: this is a virtual
  device, one opcode carrying several kinds, told apart by both header
  arguments together and refused when the body's own kind disagrees with
  them. **Its encoding byte spells uncompressed the opposite way** the
  audio channel's codec tag does, which is close enough to swap without
  noticing until a listener hears static.

  It costs a packet every ten milliseconds -- around 193 kB/s in two
  fragments, roughly 200 fragments a second, reliable and ordered and
  head-of-line with the guest list and the cursor. **That cost is why
  taking one is a decision** rather than something switched on by
  polling for it.

- **The application receives samples, never a codec**, on a poll of its
  own: a hundred packets a second sharing the event queue would evict
  the events. It refuses at once when the microphone is not accepted,
  rather than spending the caller's timeout on sound that by
  construction cannot come. What a host does with the samples is its
  business -- creating a capture device in somebody's session is not a
  shared library's decision.

- **Heard from a real client**, 11,266 packets with nothing dropped,
  nothing refused and nothing panicked. Getting there took one fix that
  is worth writing down: **the selectors are the header's second and
  third arguments, not its first two.** The first is the declared body
  length, as it is for an application message, and reading the selectors
  a position early found the length where a selector should be. The host
  matched nothing and passed over every packet as another device's --
  **in silence**, because passing over another device is what this
  opcode asks of a host that does not implement it. A client sending a
  hundred packets a second and a client sending nothing looked exactly
  the same from here.

  What separated them was a **census on the receive path**: the first
  sighting of each opcode a peer sends, with its arguments, once per
  kind. One line printed the true header and the mistake was obvious.
  It stays, because any path that ignores unknown input in silence needs
  one.

- **The decoder is the first thing here to read bytes a peer chose, and
  it is treated that way.** What it may produce is bounded from a
  constant rather than from the packet's own length, and a panic is
  caught, counted, and the state it unwound through thrown away rather
  than decoded against again.

  **Not precautionary: seventeen of forty thousand random payloads
  panicked** rather than erroring. And the failure is **a property of
  the decoder's accumulated state rather than of any one packet** -- the
  same bytes decode cleanly on a fresh decoder -- so the regression test
  replays a sequence, the fuzz target feeds sequences, and the count of
  contained panics is its own number in the guest line beside the
  ordinary refusals.

**Live against a stock client, 2026-08-23**: both codecs heard on a real
peer that chose each in its own settings, the speakers at the desk
silenced while it was connected and restored when it left, and the
sound device taken and given back with the room.

**Five of its six gate items are closed**, the last four of them from a
run with two guests seated at once: a source change survived cleanly, a
guest of either encoding joined a room that already held the other
without disturbing it, and silence was shown to cost about a hundredth
of what sound does. **What the gate still owes is the long half of the
drift run** -- thirty minutes rather than the fifteen that has been
done, because the second half is where a peer's buffer is expected to
reach an edge and re-prime, which is a peer's behaviour rather than a
fault.

**Fixed**

- **Silencing the speakers could silence every guest.** Whether the tap
  is ahead of a device's mute is a property of the device, which this
  had assumed away. A device with its own mixer applies mute and volume
  in the device, and the mix that reaches the monitor is untouched --
  which is what the local mute rests on. A device without one has both
  applied by the sound server to the mix the monitor is fed from, so
  muting it silences everybody listening and the volume control at the
  desk scales what they hear.

  Measured both ways on one machine: a capture of a virtual output goes
  to digital silence for exactly as long as the mute lasts, 301 frames
  of 600 with a tone playing throughout, and a capture of the hardware
  output is unchanged across the same mute. **A virtual output is always
  of the second kind**, and so is any device the system mixes for.

  The mute is now refused on such a device and says so, rather than
  keeping the promise to the person at the desk by breaking the one made
  to every guest. The setting is still accepted, because the device can
  change under a running host, so the check belongs where the device is
  rather than at the call. **The volume half is not refusable and is not
  ours**: on such a device the person's own control sits upstream of the
  capture, and nothing here can separate the two.

- **A capture that stopped stayed stopped.** A capture ends on its own
  thread when the sound server goes away, and it tells nobody: the host
  held a thread that had already returned, with the room still saying
  somebody was listening, and nothing read the device again for the rest
  of the session. It is the same shape as the entry below it, one level
  down -- a decision taken on a change rather than on every pass -- and
  it is why the pass that knows the room's size now asks whether the
  device is still delivering rather than assuming it from having opened
  it once.

  **Only a device that was once held is taken again**, and not more
  often than every two seconds. A capture that never opened is a machine
  with no sound server: asking it again costs a connection attempt that
  blocks the loop trying to encode, and the answer does not change.

  **A failed reopen keeps the stream that is working.** A device switch
  that will not open, or a new default output that is not ready yet, no
  longer ends the capture over it -- and a device that has genuinely
  gone stops delivering on its own, which is the path above.

  Its regression test cuts a proxy in front of the sound server, which
  produces a server going away without disturbing the one the machine is
  using. Off by default, and watched to fail without the fix.

- **A sound device that does not resolve was accepted and then took the
  sound away.** The boundary answered yes, the loop found no such device
  and the capture ended there. The name is now checked against the
  enumeration at the call, which is the only place that can refuse: the
  loop that opens it runs long after the call returned. **The setter
  only**, never the start -- a host whose sound server is not up yet
  must still be able to stream pictures.

- **Sound could not be switched on by a host that started with it off.**
  Whether a host had a sound source at all was decided once, from the
  value `enabled` held at the start, and the switch was the presence of
  that source -- so `enabled` was the one field of a structure
  documented as having no settled half that was not live. Having a
  source and being switched on are two things now: one is decided when
  the stream is built and cannot change, the other is a setting and can.

- **The boundary reported what was asked for and called it what was
  happening.** The settings are the request -- `device` is empty for a
  host following the default output, and `enabled` goes on saying yes
  after a capture has died -- so the status carries the other half:
  whether a device is being read right now, and which one it landed on.

  **The settings are not rewritten to the resolved name**, so an
  application that reads them, changes one field and writes them back
  does not pin a host that was following the default. And the state is
  read with a try rather than a wait: the loop holds it while it opens a
  device, which can take seconds against a server that is not answering,
  and a caller asking what is happening must not be parked behind that.

- **A sound device held after everybody had gone.** It was taken by the
  loop that waits for a guest and given back by that same loop -- which
  is never reached again, because the encode loop sleeps through an
  empty room rather than returning. One host held a capture, and
  somebody's muted speakers, across three sessions.

  The decision now lives where the room's size is known and is taken on
  every pass, because a room empties without anything else happening:
  no rebuild, no arrival, no error. The device moved off that loop's
  stack into the shared state, so the loop that notices need not be the
  one that built it.

- **Silence is not skipped the instant sound stops.** A peer plays only
  once it has queued its minimum -- measured at 75 to 150 ms on a
  desktop and 150 to 300 on a phone -- and reaching zero makes it wait
  that out again, so stopping at the first silent frame clipped the
  next word. The uncompressed path now holds for two seconds: past any
  pause inside speech, and still short enough that a quiet desktop
  stops spending 1.54 Mbit/s on nothing.

**Added**

- **What sound costs a guest, in the line a live run is read from.**
  Sound appeared nowhere in it: the picture's numbers say nothing about
  it, and a packet refused for a full window is invisible on the wire by
  design. The packets sent, the ones dropped and the rate the channel is
  carrying now travel with the rest.

  **The rate is the one that answers the question.** The compressed path
  keeps sending through silence, so a count that goes on climbing cannot
  tell a quiet desktop from a loud one, and only the rate falling to a
  hundredth of itself says silence is costing nothing.

- **The framing, in the protocol core.** Fifteen bytes ahead of the
  payload on the audio channel: a channel mask, the sample count per
  channel, the rate, the codec, and the channel count. Three of those
  rebuild a receiver's decoder when they change and nothing else does,
  which is what makes changing sound device mid-session free and
  changing the layout expensive.

  **Two of the fields are not what a writer's description of them
  says**, and a reader is the authority on a header. The leading word
  is the channel mask rather than a reserved zero: it selects the
  stream layout a decoder is built with, and only its low-frequency bit
  is consulted, so stereo decodes identically whether it is written or
  not -- and it is written, because it describes the payload. The byte
  beside the codec is the channel count, not half of a two-byte tag;
  the pair only looks like one because stereo makes both of them two.

- **Its own crate**, `lowlat-audio`. The two crates that look like its
  home carry a display stack and two vendor runtimes between them, and
  sound needs none of it: a machine with no graphics device still has
  audio. What the three share is the shape of the problem.

- **Capture from the desktop's own output**, over the sound server's
  socket, with the client library loaded at runtime rather than linked.
  A service outside the session is admitted to that socket without a
  credential, which is what makes this a stream rather than a helper.

  **The source is the clock.** Frames are reassembled from whatever the
  server delivers rather than pulled on a timer: fragments arrive on
  its graph's own period of 21.33 ms and not the 20 ms asked for, and
  the rate is exact even so -- sixty seconds of reading came out 47 ms
  short of the wall clock, the same figure a five second run gives, so
  it is the connect and not a drift.

  **A device name that does not resolve is substituted rather than
  refused**, so what the stream landed on is read back and compared.
  And a capture does not follow the default output on its own, so the
  loop is told when the server's state changes and reconnects. The
  device a host is actually on is published, never the one it asked
  for, because somebody else's volume control can move the stream.

- **The codec**, as a pure-Rust port rather than bindings: no runtime
  library to find, nothing new that is `unsafe`, and a bitstream the
  reference implementation was measured to decode correctly to within
  half a percent of amplitude. Encoding a frame costs 0.078 ms at the
  median and allocates nothing, asserted under the counting allocator.

- **One capture serving both codecs, and a slot per encoding somebody
  wants.** A guest that asked for the uncompressed form is sent the
  frame exactly as it was read; a guest that did not is sent the
  packet. The choice is the guest's own, from its initialization, so a
  room may hold both at once and neither costs anything per guest.

  Sound has its own channel, window and wake, and is sent whether or
  not a picture can be. Nothing is retransmitted: a window with no room
  refuses the whole message, which drops a packet rather than leaving a
  gap a peer would wait on, and a guest that stops draining loses its
  own packets without holding a slot the room needs.

- **The sound device is held while somebody is listening and not
  otherwise**, opened for the first guest and given back with the last.
  It outlives an encoder rebuild, which a guest does not notice and
  which would otherwise cost a gap in the sound for a change to the
  picture.

- **The speakers at the desk can be silenced while a guest is
  connected**, off by default. The tap is ahead of the device's own
  mute, so what a guest hears is unaffected. It **restores rather than
  unmutes**: the state is read first and undone only when this host is
  what changed it and it is still that way, so somebody who muted their
  own speakers keeps them muted and somebody who unmuted mid-session is
  not re-muted. It moves with the device.

  **Its live test failed the first time**, which is why it is written
  down here: the restore waited on the same flag that had just stopped
  the loop, so it gave up at once and left the speakers muted after the
  process exited. That is the worst failure this feature has -- silent,
  and on somebody else's machine. The restore now takes no cancellation
  and a short deadline of its own.

- **What sound costs comes off the picture's ceiling.** The rate
  controllers measure the video channel and know nothing of the audio
  one, so a host that ignored it would send the configured rate plus
  whatever sound costs -- five percent of a thirty megabit session for
  a guest on the uncompressed form. It is taken off the top, before the
  division, because every guest carries its own.

- **Sound is configured from the boundary, and every field is live.**
  Unlike video there is no settled half: one structure is both what a
  host starts with and what the setter takes. Switching sound off gives
  the device back and restores the speakers; the rate is read on the
  frame that uses it; the permission for the uncompressed form is read
  by everything that produces, prices or labels a packet, through one
  accessor, because a guest sent one encoding and told it is another
  hears noise.

  Enumeration answers before hosting starts and without disturbing a
  host that is running. **The identity is the monitor of an output
  rather than the output**, because that is the device a host reads.

- **Silence costs what it costs, which is not what the plan assumed.**
  Measured: the compressed path collapses digital silence to 1.2 kbit/s
  against the 128 it carries with sound. So it is sent compressed --
  a peer whose buffer drains pays for it audibly when sound returns --
  and skipped uncompressed, where it would spend the whole 1.54 Mbit/s
  saying nothing.

## 8: public C ABI (in progress)

**Fixed**

- **An output identity was bounded by the shortest thing it carries.**
  Sixty-four bytes is the shape of a display connector name; the same
  array holds the sound server's own name for a device, which on the
  development machine is fifty of those sixty-four before any USB serial
  or profile suffix, and a display identity on Windows is an operating
  system device path bounded at 260. The failure is silent -- a name
  that does not fit is truncated, and a truncated name resolves to
  nothing, so enumeration would hand back an identity that could never
  be selected. The bound is 260, set by the worst case rather than by
  the observed one.

**Added**

- **The boundary's skeleton, and the four mechanical gates.** Version, status
  codes and their descriptions, the containment every entry point runs inside,
  and one entry that panics on purpose so the containment can be tested. The
  header is generated from the definitions and committed, and a test that
  regenerates it fails when the two disagree.

  **The generated header is built from the ABI module alone, not from the
  crate.** Generating from the crate publishes every public constant in it: the
  first header carried the guest cap, the pointer hold and four other numbers
  that have nothing to do with the boundary, and an application including it
  would find its own names redefined. Naming the one file makes publishing a
  decision, and it forces the other half of the rule -- a type that crosses the
  boundary is defined at the boundary, because nothing else is visible from
  there.

  **Status codes are an integer with named constants rather than an
  enumeration.** A status travels back in as well as out, ending a guest
  carries one as its reason, and an application is free to hand back a number
  nobody defined. Reading an undefined discriminant into an enumeration is
  undefined behaviour, so the type that crosses is one where every bit pattern
  is valid.

- **A bounded event queue, and the seam does not hold it.** Every other call
  into the seam is a lock and a copy; a poll waits for as long as its caller
  asked. If the two shared a lock, a poll with a hundred millisecond timeout
  would stop a hundred milliseconds of everything else, so the queue is handed
  to its consumer once and the seam only pushes into it. Handing it over is
  what makes the single-consumer rule true rather than something to remember:
  two consumers would each see part of the stream and each be told a different
  fraction of what was lost.

  **Bounded in bytes as well as in events, because a count of events is not a
  bound.** A message body may carry a megabyte, so a queue limited only by how
  many it holds is limited to that many megabytes. The oldest go first, the
  count of what went travels with the next event delivered -- the only place it
  can be reported, since the drop happened because nobody was listening -- and
  **what was just handed over is never what gets dropped**, so a body larger
  than the whole budget empties the queue and is still delivered rather than
  vanishing with nothing to say it did.

  Waiting is the wait and wake pair rather than a condition variable, which is
  the house rule and the reason it is: the two halves are one primitive. The
  arrival count is sampled before the queue is found empty, so a push landing
  in between changes the value the sleeper is parked against and the wait
  returns at once instead of sleeping through it.

- **The handle, the event union, and the poll that fills the caller's buffer.**
  An opaque handle the application holds, created and destroyed, poisoned by a
  contained panic and refusing everything afterwards except being destroyed.
  Events cross as a tagged union of plain structs with fixed arrays and no
  pointers, so there is nothing to free and nothing to marshal.

  **A body that does not fit consumes nothing.** The length it needed is
  reported, the event stays at the head, and the next call with room delivers
  it -- which is what lets an application run a small buffer instead of sizing
  every poller at the ceiling. A caller that passes no buffer at all is saying
  it does not want bodies; the event still reports how long the one it gave up
  was.

- **Hosting starts and stops from the boundary**, and the configuration field
  set is settled with it. No resolution: the display decides the picture's
  size, the encoder follows, and `fps` is a ceiling over whatever the display
  runs at rather than a target. An output identity, empty meaning whichever the
  host would pick on its own. Reflexive servers as a fixed array with a count
  rather than a pointer and a length, so the structure stays one blittable
  block with nothing in it to free.

  **Codec, encoder and rotation are named by enumerations and carried as plain
  integers**, and every one of them is checked at the boundary rather than
  converted. The application fills that structure, so each field is whatever it
  wrote; reading one back as a variant would be reading a value nothing
  defined. That is the same rule the status codes follow, arriving from the
  other direction -- and it is why the enumerations have to be asked for
  explicitly in the header, since nothing in a signature references them.

  Starting twice is refused rather than quietly reconfiguring: a second
  configuration that looks accepted and is not is a host running settings
  nobody can see. Stopping and starting again on one handle works, and the
  queue outlives the seam, because what was raised on the way down is still
  worth polling.

- **A configuration split into what is settled and what changes.** Frame rate,
  bitrate, its floor, the full-rate permission and the output can all be
  changed while a host runs; the codec, the encoder, the congestion level, the
  ports and the guest limit are settled when it starts. They are separate
  structures rather than one with a comment, so an application cannot ask for
  something whose answer is "not while this is running". The live half is
  applied without rebuilding anything: a bitrate re-bases the budget and
  reaches the encoder through the reconfigure the rate loop already performs,
  and a frame rate changes the pacing from the next frame. The output is the
  exception in cost rather than in kind, rebuilding around the new source for
  one coded refresh.

  **The floor moves down with the ceiling.** A ceiling lowered under a floor
  that stayed leaves every controller pinned at a rate the operator has just
  asked not to exceed, which reads as a bitrate setting that does nothing.

  **Rotation left the configuration with the resolution.** A display decides
  its own orientation exactly as it decides its own size, so asking for one is
  the same request as asking for a mode. Nothing reads it from the display yet,
  so a stream is declared flat until something does.

- **The signaling seam at the boundary**, which is the last thing standing
  between an application and a connected guest: register an offer, trickle
  candidates, approve, end. Everything it carries arrived over a transport this
  library does not have and does not want, so all of it crosses as fixed arrays
  with nothing to free.

  **Registering is not approving**, and the two costs are why: registering is
  bookkeeping, approving opens a socket and starts this guest's threads. An
  application that declines simply never approves. **Every refusal is its own
  status**, in the band the partition set aside for admission, because the
  right response differs per outcome -- a full host declines the offer, a race
  with teardown is dropped, and neither is a crypto failure. A full host in
  particular must *decline*: nothing in the protocol reports a host that never
  replied, so a peer given silence sits connecting until its own deadline.

  **Approval reports the port that was bound, and takes none.** The bind walks
  when a port is taken, so the port is an answer rather than a request;
  advertising the configured one gives a peer an address that answers checks
  and never establishes. The credential arrays are sized by the media key,
  which travels as 254 characters -- anything shorter truncates a key into one
  that decrypts nothing and reports no reason.

- **The roster and application messages at the boundary**, in the two-call
  shape: ask how many guests there are, then pass an array of that many.
  Nothing is allocated on the caller's behalf. A buffer smaller than the roster
  is filled as far as it goes and told what it needed, because the roster moves
  and a caller that sized its array a moment ago must not lose the call for it.
  **The guest structure is the one that cannot carry its own size**: the caller
  walks an array of them by stride, so a size written per element says nothing
  about how far apart they are, and the count is the versioning instead.

- **The three events only their own producer can raise.** What is being
  captured comes from the loop that rebuilt, because nothing above it knows
  whether the output moved or the display resized. The pointer's owner comes
  from inside the arbiter's lock, because a guest thread can only report that
  the pointer is now its own -- which is also what it would report on every
  message while it merely keeps holding it. And the fatal one comes from the
  loop that could not build an encoder for anybody.

  **The fatal event is never dropped, and the rule is not oldest-first with an
  exception.** A queue under pressure discards the oldest *droppable* event, so
  a fatal one sitting at the front is not the first thing thrown away -- which
  is exactly what a plain oldest-first rule does to the one event whose loss no
  count can convey. Holding it does not make the queue unbounded; everything
  droppable still goes.

  **A guest that is chronically behind is still not an event.** The
  skip-and-resync cycle exists; what is missing is the threshold that makes a
  cycle chronic, and adding the event first would mean firing on every skip or
  choosing a number nothing measured.

- **Ending a guest and changing what it may drive**, both through one
  per-guest channel: only that guest's own thread may touch its session or its
  input devices, so an ask is delivered to it rather than applied behind its
  back. A kick leaves its reason where the stream leaves one, so the ending is
  the single path that already knows how to end a guest -- the message, the
  moment for it to arrive, and the seat going back. **Zero is refused as a
  reason**: a peer carries on through a status of zero, so a guest kicked with
  one is told nothing and stays exactly where it was.

- **Output enumeration, and a pre-flight that says why a host cannot start.**
  The two ways of failing are indistinguishable afterwards -- a host that cannot
  capture fails deep in the stream loop, and only a log separates "nothing is
  lit" from "this process may not read what is".

- **Host status, and log lines an application can receive.** The callback is
  replaceable although the sink beneath it takes one installation, so an
  application changes where its logs go rather than being refused because
  something is already there. The message crosses as a NUL-terminated copy,
  which is the one allocation on that path: a Rust string carries a length
  rather than a terminator, and handing out a pointer to one hands out
  something C cannot read to the end of. The level decides what is **formatted**
  and not only what is delivered.

- **A host in C#**, which is what the boundary was built for. It imports the
  shared object and no package: the signaling is written against what its own
  runtime ships with, because a seam proven by borrowing this library's own
  signaling is not proven at all. Every call an integration makes runs from
  there -- the pre-flight, enumeration, start, the four-call seam, the roster,
  messages, permissions, a kick, the event pump, the log callback -- and the
  application's own admission policy sits where it belongs, which is outside.

  **No marshalling directives in any structure.** A managed boolean is four
  bytes to a marshaller and pinning it to one takes the directive that stops a
  structure being blittable, so the mirrors carry a byte with a property over
  it. That is what lets the interop be generated at compile time rather than
  walked field by field at run time, and it is the property the boundary was
  shaped around.

- **Telling every guest who is in the room**, which the boundary could not do
  at all. It travels on its own opcode and is addressed to everybody; a peer
  cannot ask for one and finds itself in the list by number, so a guest never
  sent one does not know what it is. An application had `send_user_data` and no
  way to send this.

- **What a guest is, and what it is doing.** A guest now carries the attempt it
  was registered under -- the link between the seam's two halves, since
  everything before a guest is seated is addressed by attempt and everything
  after by number. Metrics live behind their own call rather than inside the
  guest, because a guest is an array element and an array element cannot carry
  a size: it is fixed for the major version and metrics are the numbers most
  likely to grow.

  **They report what this host can answer for.** The congestion controller's
  own inputs, the measured rate, encode time and the smoothed round trip, plus
  when each kind of input last arrived -- the one question an application
  kicking idle guests can ask nobody else. A peer's decode time and its queued
  frames are the peer's to know, and reporting either would be reporting a
  number this host made up.

- **The event queue outlives the host on it.** It exists from the moment a
  handle does rather than arriving with a host, so a poll before hosting waits
  on something real instead of a placeholder that slept for the timeout, and
  what a host raised on the way down is still there to be taken after it has
  stopped.

- **The daemon's own lines go through the log**, so one run is one account:
  the same level, the same timestamp, the same stream. It had been printing
  operational lines on standard output while the library wrote to standard
  error, which is two stories about one session in two formats. The `--outputs`
  listing stays on standard output, because that is a question answered rather
  than a run reported.

- **Emitting at the frame rate when nothing changed is off by default.** It is
  a permission rather than a behaviour -- nothing here skips a repeated picture,
  and a host that keeps sending costs bitrate rather than being wrong -- so
  defaulting it on would promise to spend that bitrate whatever becomes
  possible later.

**Found by running it**

- **A field the boundary accepted and then dropped.** The permission above was
  read from the configuration at start, checked, and never carried into the
  stream, because the stream's own configuration had no such field: the live
  cell was built from a default and what the caller asked for went nowhere. It
  reads back wrong immediately, which is how it was noticed -- an application
  setting it and then asking would be told the opposite. **A field silently
  ignored is worse than one refused**, because the application believes it
  asked.

- **An attempt that is not ended holds its seat.** A guest's loop stopping is
  reported as an event, but the attempt stays registered until the application
  ends it -- and while it does, it holds that guest's number, its seat and its
  port. An application that removes the peer from its own bookkeeping and stops
  there leaves a peer that has gone still on the roster and still counting
  against capacity, so a host fills up over a few disconnects and refuses
  offers with nothing connected. Found against a real client, which showed one
  guest still present after it had left.

- **A rule the test could not have exercised.** A stamp landing at the very
  first millisecond must not be written as zero, because zero is how "never"
  is spelled -- an application would read a guest that typed as the session
  opened as one that has never typed. The test for it went through a seated
  guest that sends nothing, so the stamping was never reached and deleting the
  rule changed no result. It is now tested against the stamping itself.

- **A log with no clock answers none of the questions logs are read for.**
  Every diagnosis this project has made from a log came down to an interval --
  how long a wait actually waited, how far apart two frames left, whether a
  periodic line stopped -- and the default sink printed a level and a message
  and nothing else. It now stamps the elapsed time since the first line:
  monotonic rather than a wall clock, because that is the quantity being read
  and it needs no timezone to mean something.

- **A pre-flight that only checks whether a plane is lit passes when capture
  will fail.** Enumerating a connector and finding its framebuffer both succeed
  without the capability; getting the buffer handles back out of it does not,
  and a framebuffer with none is what every later stage fails on. The first
  version asked the weaker question and answered that this machine could host
  while running as an ordinary user. Measured both ways on a real display: the
  same binary now reports the display unreachable as a user in the `video`
  group and ready as root.

- **Every guest ran the most aggressive congestion control.** The controller
  built for each guest was pinned at level zero, which the level table names as
  compatibility-only and explicitly not the default -- its threshold declares
  congestion on any stale fragment once the send window passes its floor, so
  the bitrate was cut more eagerly than any measurement intended. Found while
  deciding whether the level was worth making configurable; it turned out to be
  worth fixing.

- **A check that watched the wrong side of the change.** The live settings were
  read back through the same cell the setter had just written, so pinning the
  counter the loop reads -- making it blind to every change -- passed the entire
  suite. The decision is now a function of its own with a test that fails both
  ways: once when a change would not be seen, once when it would be applied
  again on every pass.

- **A poll with nothing to poll must still cost the time it was given.** With
  no queue yet -- an application starts its polling thread before it starts
  hosting -- the call answered immediately, which turns that thread into a spin
  on a core. **The C harness found it by timing the call**, and the unit test
  written for the same behaviour could not have: it asked for a timeout of
  zero, which is the one value that makes returning at once correct.

- **A gate that tests the wrong artifact reports on the wrong artifact.** The
  containment check loads the built shared object on purpose, because the
  library form linked into a test answers for the test's build settings rather
  than for the shipped one. It then passed with the containment deleted: a test
  binary depends on the library form and nothing asks for the shared one, so
  the file being opened was eight hours old and belonged to an earlier command.
  The gate now builds the object it is about to open. **Every check here was
  then made to fail on the fault it exists for** -- a panic crossing the
  boundary, a name exported without the prefix, a stale header, a header that
  does not compile, and a header that compiles as C but not as C++ -- because
  until it has failed once, a check has only been shown to pass.

## 9: capture (in progress)

**Added**

- **Absolute input placed within the captured output.** An absolute device is
  spread by the layer above over the whole desktop, so a coordinate normalised
  against the picture alone lands proportionally short of where it belongs on
  any desktop bigger than that picture: a 2560-wide picture on a 4480-wide
  desktop reached its own right edge 57 percent of the way across and the rest
  of it could not be reached at all. The mapping now clamps into the picture,
  converts into the captured output's rectangle, and places that rectangle in
  the desktop; with one output the rectangle is the desktop and the two
  conversions cancel, so nothing about the single-display case moves.

  **The rectangle and the desktop come from the session, because nothing below
  it knows them.** A controller reports its position inside its own
  framebuffer, which reads as the corner whatever the desktop looks like, and a
  compositor's own virtual output has no controller, no connector and no plane
  at all. The layout is asked for once when the display opens and matched to
  the captured output by the name both sides know it by. **A session that does
  not answer is not a degraded case**: one output is exactly what the axis
  already spans.

  **The clamp is part of the fix rather than tidiness.** A coordinate past the
  picture puts the pointer on the neighbouring output, where the pointer plane
  this host reads goes empty -- which it cannot tell from an application hiding
  the pointer, so the peer is told to switch to relative motion, its cursor
  disappears, and it has to be walked back by hand before the mode clears. The
  reported edge flicker was that cycle repeating, not a stream fault.

  It also **restores the pointer hotspot on a multi-display desktop**, which
  was silently lost: the hotspot is the difference between where a guest
  commanded the pointer and where the display then drew it, and under a
  compressed mapping that difference is negative for all but the first few
  pixels, so every sample was refused and every shape fell back to no offset.

**Found by running it**

- **Leaving a walk early takes what the walk was also doing.** The pass that
  finds the lit display plane is the same one that collects every pointer
  plane, because which pointer plane to use cannot be decided until the lit
  controller is known. Stopping at the display plane did the first job and
  abandoned the second, so the display opened with no pointer at all and a
  guest saw only its own client's fallback shape. It was introduced with named
  selection and hidden by it: the exit only ran when an output was named, and
  nothing named one until capturing the main screen made every run a named one.

**Added**

- **The encoder follows the display.** A conversion target is allocated on the
  device the display is on, and an encoder belonging to another cannot take it,
  so the encoder is a consequence of where the display is rather than a
  preference. It is resolved on every rebuild, which is also what makes a
  display that moves to another card *followed* rather than merely noticed --
  previously the guests were ended with a reason and nothing recovered.

- **Capturing nothing in particular means the main screen.** The search took
  the first device the kernel enumerated, which is an ordering, and on a
  machine with two cards picked the secondary one. It now prefers the output at
  the desktop's own corner: nothing in a layout says "primary", but every
  arrangement puts one output at the origin and hangs the rest off it.

- **What a peer is told about the capture is what is running**, not what was
  asked for. A guest can switch outputs and a display can move by itself, and
  only the loop that rebuilt knows which happened. Changes are pushed rather
  than waited on, because a reader asks after it acts: a change it did not
  cause never reaches it, and a change it did cause may not have landed by the
  time it asks.

- **A guest naming an output nothing is lighting is refused** where the request
  arrives. Refusing it later means failing to open a display, which ends every
  guest on the stream including the one that asked.

- **A guest is told who else is connected** ([01 §11.2b](01-protocol.md)).
  The same body reaches every guest and the second argument does not: each is
  sent its own number alongside, because that is how a peer finds itself and
  learns what it may do. Sent whenever the room changes, because a peer has no
  way to ask.

  **This was recorded as gating nothing and that was measured against one
  question.** Frames render without it, which is all the first gate asked. What
  actually depends on it is everything a peer decides from knowing what it is --
  a client that never receives one hides its own settings entirely, and finding
  that out cost a day spent on the messages that *reply* to a question rather
  than the one nobody asks.

- **The daemon speaks an application protocol** an established client already
  has: the queries it sends on connecting, the configuration and output listing
  it expects back, and a configuration it sends when somebody changes one. None
  of it is in the SDK, which carries the body and never looks inside it.

  Three things running it against a real client settled that reading could not.
  A stream is described by **what it is producing**, per query -- described from
  configuration it reported a size nobody was streaming and named no output at
  all. **The word for no output means opposite things in the two directions**:
  from a host, a stream that has none; from a client, the *Auto* entry asking
  for whichever the host would pick. And **a requested output is checked against
  what is really lit before it is acted on**, because an unknown name is refused
  by failing to open a display, which ends every guest on the stream including
  the one that asked.

  Outputs are named by connector and size rather than by what the display calls
  itself, which is a deliberate divergence: a machine with two identical
  monitors otherwise offers two entries under one label.

- **Application messages, both directions.** The framing had existed since the
  protocol core was written and nothing used it: one arriving was counted and
  dropped, and there was no way to send one. A message now reaches the
  application as an event carrying its sub-identifier and the guest it came
  from, and can be sent to one guest or to all.

  **Nothing here reads the body.** The sub-identifier and the text are an
  application's own protocol; two applications using the same opcode are
  speaking different languages over one channel, and a host that acted on
  either would be choosing between them.

  **The terminator is written on the way out and not required on the way in.**
  A peer reading the body as a C string runs past one that ends without it, so
  it is always written and always counted -- and written once, because the
  declared length counts both and a second one becomes part of the message. On
  the way in it is stripped if present and never insisted on: this is a
  pass-through, and refusing a message because a peer framed its own payload
  differently discards something there was no entitlement to judge.

  **A body past the ceiling is refused locally.** One byte over is dropped at
  the far end with nothing said, so a sender that does not check loses the
  message and cannot find out why.

- **Which output to capture, chosen by name.** A device can be driving more
  than one screen, and the walk that found the picture took whichever plane the
  kernel listed last -- a coin flip between two monitors that changes with the
  hardware. An output is now named by its connector scoped to its device, such
  as `card0:DP-2`, because a connector name is unique within a device and not
  across them and an index moves whenever a cable does. The listing reports
  every lit output with its rectangle in the desktop.

  **A name that is not lit is refused, never fallen back on.** Capturing a
  different screen from the one asked for looks like the selection working, and
  the person who asked is the one least able to see that it did not.

  **Only what the display device is scanning out can be offered**, so an output
  a compositor invented does not appear: it has no controller to read. The
  desktop extent printed beside each output is what shows that there is more
  screen than this.

- **Capturing a different output mid-session**, through the rebuild a display
  changing size already uses. The guests keep their seats and their channel and
  are told the reference chain restarted; it costs one coded refresh. Two
  outputs of the same size are not a special case, because the content is
  entirely different and the refresh is owed either way.

**Found by running it**

- **A cached pointer keeps the offset it arrived with.** A peer that keeps
  pictures is sent a name, a name carries no hotspot, and the far side applies
  one only when a picture arrives. The hotspot is derived from a guest's own
  command, so every shape necessarily travels once before its hotspot is known
  and carries none at all -- naming it from then on froze that, and an I-beam
  drew half its own height low while an arrow looked right, because an arrow's
  offset really is near nothing. What a peer holds is now the picture and the
  offset it came with, and only both together are a name. Every earlier run
  used a peer that does not cache and is therefore sent the picture every time,
  which corrected itself on the next frame.


- **A guest is shown the pointer**, read once on the thread that owns the
  display and reported per guest, because what a guest is owed depends on what
  it already holds. A peer that declared no pointer cache is sent the picture
  every time; a full cache is emptied rather than evicted from, because the far
  side cannot report what it dropped.
- **A guest is shown when the pointer is not its to move.** With the pointer
  arbitrated, a guest that does not hold it had its input dropped and nothing
  happened, which is indistinguishable from a session that has stopped
  responding. It is sent a refused shape instead and gets the real pointer back
  when its turn comes. The shape is loaded from the desktop's own icon theme
  rather than drawn: those files carry a picture and its hotspot together, and
  nothing here can derive a hotspot for a shape the display never draws.
- **The hotspot, derived from the host's own injection.** Nothing reports one,
  and the far side draws the picture against its own pointer, so the offset it
  applies is the one the host sends and zero draws every pointer down and to
  the right of where it is. A guest commands a position, the display draws the
  shape with its point on it, and the difference is the hotspot: sampled once
  per command on the read after it, refused unless it lands inside its own
  shape, and cached per shape.
- The scanout capture backend: enumerate the display pipeline, describe the
  primary and cursor planes with their format, modifier and per-buffer pitches,
  and export those buffers for import elsewhere. It reads no pixels; a
  framebuffer leaves here as file descriptors.
- A diagnostic that prints every transition the display pipeline makes, so
  format changes, pointer disappearances and pointer redraws are observable
  while a desktop is driven by hand.
- The device the display is on, opened by matching the node's own numbers as
  the driver reports them. Exact, where a name or an index is a coin flip on a
  machine with two cards.
- Import of a captured framebuffer with no copy, the tiling modifier and
  per-plane pitches handed over rather than inferred.
- Colour conversion on the device: one compute shader for every input depth,
  writing a two-plane result through a view per plane. The two-plane format
  reports no write support on any device here while each of its planes reports
  it everywhere, so the views are the only way in.
- The converted frame handed out as a descriptor an encoder can take: untiled,
  two planes in one allocation, and laid out so the colour plane begins exactly
  one luma plane in. That is not a choice. An encoder registering a frame by
  pointer is given one address and one row length and assumes it, with no field
  in which to say otherwise, while a driver asked to lay out a two-plane image
  put the colour plane 49152 bytes further on. Two images bound at offsets of
  our choosing settle it, and the result needs less machinery than the
  two-plane image it replaced. The allocation is exportable as either handle
  kind, so the encoder is chosen at the handover.

- The encoder taking a converted frame directly, with no upload. Registration
  needed only an address and a row length, so the existing path is unchanged
  and a frame already on the device skips the copy entirely.

- The real desktop as the stream's frame source, in place of the generator.
  The display node is discovered rather than configured, the plane is re-read
  every frame, imports are kept per buffer of the display's rotation, and there
  is one conversion target per picture in flight.

- The pointer read off its plane and cropped to what is actually drawn, the
  image form the wire carries it in, and the pointer message itself. The host
  wiring that would send them is not written yet.

**Found by running it**

- **Plane position needs the atomic capability, not just universal planes.**
  Without it a plane carries no position property at all, and a reader that
  defaults a missing property reports a pointer parked in the corner rather
  than a value that does not exist. Both capabilities are requested at open so
  a driver that cannot answer says so once; a missing property is an error.
- **Plane coordinates are signed in an unsigned field**, and go negative in
  ordinary use: the first corrected run read a pointer two pixels past the left
  edge, which reads as four billion pixels the other way if taken unsigned.
- **The scanout pixel format changes several times a minute.** Ten-bit for the
  composited desktop, eight-bit whenever a fullscreen surface takes the display
  over, and back again. Modifier, stride and plane count are identical across
  the change, so nothing about the buffer announces it
  ([07 §3.3](07-platforms.md)).
- **A pointer leaving the hardware plane is not the relative-mode signal.** It
  leaves both when an application hides it and when it merely grows past what
  the plane can carry, at which point it is still on screen and in use. Only
  the first means relative, so that signal has to come from inside the session
  ([07 §2.1](07-platforms.md)).
- **A pointer shape cannot be detected from metadata.** The buffer identity
  turns over as the pointer moves and carries no information about what the
  pointer looks like, so the shape has to be read and compared. The buffer is
  linear and maps directly, and it is a fixed size whatever the pointer is, so
  the extent comes from the alpha channel.
- **A peer that dies with a full send window is never reaped.** The window
  climbs to its cap, every fragment goes stale, and the host retransmits at
  three times the configured rate indefinitely. The process stays up, which is
  worse than exiting: one that dies gets restarted and this one consumes the
  uplink. The same session ends three other guests correctly, so the reaping
  path is not broken in general.
- **A source that imports once is indistinguishable from a working one until
  you watch it move.** The display cycles through a pool of buffers as it
  draws, so one import reads one buffer of that rotation for ever. The stream
  decodes perfectly, every stage reports success, and the picture never
  changes. The check is therefore that consecutive pictures differ, not that
  the file decodes.
- **The whole path produces a picture something else can read.** Thirty frames
  captured from a real desktop, imported, converted and encoded with no copy at
  any stage, decoded outside the project as yuv420p, limited range, BT.709.
  That is what settles the frame layout: a colour plane in the wrong place
  shows as garbage chroma, and there is none.
- **A desktop is a poor test vector for colour.** Comparing a conversion round
  trip against the source separates a correct matrix from a wrong one by under
  three times, because a grey pixel gives every matrix the same luma and no
  chroma at all, and a dark desktop is almost entirely grey. The figure that
  moves is the one taken over saturated pixels alone. The check that settles it
  is eight saturated colours against the transform computed on the processor,
  which agrees exactly and needs a driver rather than a graphics card, so it
  runs by default and in continuous integration.

**Fixed**

- **A button is released on the device that took it.** Which pointer device an
  event goes to follows whichever kind of motion arrived last, and a peer
  changes kind mid-gesture, so a release could reach a device that never saw
  the press while the kernel went on holding the button down on the one that
  did. The press still follows the pointer that produced its position; only
  the release is pinned.
- **The acquire stage measured a clock against itself** and reported zero on
  every display run, hiding capture and colour conversion inside a figure
  nobody could break down. Measured on the integrated device at 2560x1440, the
  two halves of 7.5 ms are 2.1 ms of capture and conversion and 5.3 ms of
  encode.
- **A display that has left the device is noticed.** A controller whose
  connector is unplugged keeps scanning out, holding the last picture it was
  given, so every read succeeds and the only thing wrong is that the picture
  never changes again. The connector is what says so.
- **A framebuffer identifier is not a buffer.** GPU imports were cached against
  it and the kernel reuses them: measured over a monitor switched off and on,
  two identifiers came back naming different memory, so the encoder was fed a
  picture from before the display went dark, alternating with live frames until
  the cache turned over. The export has an identity and it is what the cache is
  keyed on now.
- **A display that changes size rebuilds the stream**, and a peer's declaration
  rebuilds it too rather than waiting for an explicit request. Both are the same
  shape: something the encoder is built around changed, and only a message from
  a peer was being treated as a reason.
- **Deriving the hidden signal from the pointer plane**, which took four goes
  and is now written down in [05-host.md §8.4](05-host.md). It must be
  debounced, it must not speak before a pointer has ever been seen, and only a
  read that examined the pixels may say a pointer is still there. And the plane
  chosen has to be the one on the controller that is lit: a card has one per
  controller, and the others never have a pointer on them.
- **A pointer redrawn into the buffer it already occupied was never noticed.**
  The pixels were read only when the plane's framebuffer identifier moved, and
  a compositor that redraws a pointer in place defeats that: a browser's link
  pointer became an arrow with the identifier unchanged, and a guest kept the
  hand while the screen showed the arrow. Thirteen of nineteen shape changes in
  twenty seconds of ordinary hovering arrived in the buffer that carried the
  previous one, so the identifier is not even usable as a hint. The picture is
  now read on a cadence instead, and the position every time, because the two
  cost three orders of magnitude apart: 0.006 ms to describe the plane against
  about 3 ms to look at the pixels.

  **The pixels are copied out in bulk before anything scans them**, which is
  worth more than reading fewer of them: the mapping is uncached, and touching
  every fourth byte of it to find the drawn part measured 43 ms against 6.6 to
  copy the same bytes out and 0.025 to scan the copy. Only the first 64 rows
  are copied, with a full copy behind it for a pointer that is not in them.
- **A guest described the stream with the configured size rather than the one
  it produces.** A display decides its own size and the stream follows it, but
  the guest kept the configured numbers, and the size a peer is told is the
  coordinate space its absolute input comes back in. Every position therefore
  arrived scaled by the ratio between the two, quietly and proportionally: a
  2560-wide display described as 1920 reached the right edge of the screen
  three quarters of the way across the picture. The size is now read from the
  stream and re-read while the session runs, because a guest is seated before
  the stream has opened a display, and a display can change size afterwards.
- **A window of stale fragments was re-sent whole on every pass.** The
  outstanding cap was applied to fragments awaiting a first send and to nothing
  else, so retransmission had no ceiling at all: a peer that stopped
  acknowledging was sent **74 Mbps against a configured 10**, decaying to 21 and
  staying there. The cap now stops the scan rather than one branch of it, and a
  fragment in a retransmitting state counts against it whether or not it is due
  this pass -- without the second half the window behind the first hundred is
  admitted every pass and the ceiling does not hold. The same cut against the
  same peer now measures **5.30, 2.64, 1.77, 1.77, 1.77 Mbps**.
- **A datagram the path refused took the session down with it.** A send error
  was returned out of the shell's turn and the guest loop stopped on it without
  reporting an outcome, so a local filter rule, a route that had not come back
  or a link that had gone ended a session silently: nothing reaped the attempt,
  and its port, its seat and its share of the advertised capacity were never
  released. A refused datagram is now dropped like the loss it is, logged on the
  edges of an outage rather than per datagram, and a loop that does stop reports
  why. **Found by a live run**, not by a test: the two faults compose, and the
  first one hid the second.
- **A session nothing could be delivered on was never ended.** Liveness watched
  the inbound direction only, so a peer that keeps acknowledging on the cadence
  while it has stopped receiving satisfied it indefinitely, and the whole send
  window was retransmitted at 88 to 92 Mbps against a configured 30 for as long
  as the session was allowed to last. A channel that has held outstanding
  fragments with none of them acknowledged for fifteen seconds now ends the
  session with an outcome of its own, so a live run can tell a peer that went
  away from a peer that stopped reading.

  **Judged on the acknowledged count, not on the window.** A congested path
  fills a window and looks identical from the send side, and it acknowledges
  throughout; the two are told apart only by whether the count moves. And
  judged per channel, because a peer that has stopped draining one ring keeps
  acknowledging the others, so a figure summed across them is refreshed by the
  cheap traffic while the expensive traffic goes nowhere.

## 6: HEVC (closed 2026-08-18)

**Added**

- The codec and the encoder backend are chosen at startup and drive the same
  loop, so a stream can be HEVC on the vendor backend without a second
  pipeline. A stock client decodes it at 60 fps.
- HEVC on the open backend: a slice header for that codec, its sequence,
  picture and slice buffers, and its three parameter sets carried together in
  one packed header. Both codecs now run on both backends through the same
  loop. A stock client decoded 2072 frames at 1920x1080 and 60 fps, decode
  1.1 ms, encode 3.3 ms, zero loss and zero retransmissions.

**Fixed**

- The second codec's parameter sets declared a coded size rounded to the
  standard's minimum block. The device codes at a coarser alignment and
  corrects the size in the set it is handed, so a picture came out eight rows
  taller than asked for with no conformance window to crop it.
- The same sets left the per-block quantiser delta disabled, which on this
  codec is the only handle rate control has. The configured bitrate did
  nothing without it.
- The same sets declared wavefront parallelism, which requires entry point
  offsets in every slice header. Those are byte counts into slice data that
  the side writing the header never sees.

- **The capability a guest declares is read from both places it arrives in**
  ([01 §11.5](01-protocol.md)), and a guest's reinitialization request now
  changes what the stream codes rather than only forcing a keyframe. A live
  client moved a session between the two codecs in both directions with zero
  loss and one frame-rate sample below sixty across the change.
- Every opcode a peer sends is logged once, with its arguments, so what a
  peer actually speaks is on record rather than inferred.

- **A session the host cannot serve ends with a reason** ([05 §6.2](05-host.md)):
  no room, no encoder for what was asked, no capability report from the
  device, or an encoder that stopped answering. A guest used to sit
  connected receiving nothing until its own liveness deadline noticed,
  minutes later, and then blame the network.
- `--max-guests` sets the advertised capacity and the number of seats,
  which were previously one hardcoded number.

**Fixed**

- An encoder configuration message names the stream it is about, and the
  index was being ignored. A peer sends one for each stream it holds, and a
  client was observed declaring for its secondary streams before the one it
  was receiving, so the host recorded a capability about a stream nobody was
  sending it and would have acted on it.
- A build that fails no longer ends the encode loop. It goes back to
  waiting, so the next guest gets its own attempt at the device -- and the
  waiting retires the seats it is waiting on, without which the loop saw a
  guest that had already left, called it occupied, and rebuilt the encoder
  that had just failed nearly ten thousand times a minute at 76 percent of
  a core.
- A maximum picture size of zero was read as a stated ceiling. Peers exist
  that declare no maximum at all, and a ceiling of nothing is not one.

**Notes**

- **Verified against stock clients, and against two guests at once.** A client
  moved a live session between the codecs in both directions; with two
  seated, the move waited until both agreed and then changed for both. A
  third guest arriving at capacity was declined in signalling.
- **Two guests on a wide-area path behind one uplink fill their send
  windows** and retransmit at several times the configured rate, recovering
  each time; two guests on a local path peak at a window of fourteen. The
  delivery gate behaves correctly throughout and no picture broke. Left open
  against multi-guest delivery and the retransmission scan, neither of which
  is this phase.
- **A stream that encodes without error can decode to nothing.** All three
  fixes above are of that shape, and none of them fails a call. Two were
  found by encoding the same input with a second encoder on the same device
  and comparing the two streams field by field, which is the method to reach
  for first.
- **The coding tools a parameter set declares have to be the ones the device
  actually uses**, not the ones the writer would prefer. A tool declared off
  and used anyway produces a bitstream a decoder reads with the wrong syntax,
  and it reports a decode failure rather than a mismatch.
- **A capability request is answered against every seated guest, not against
  the guest that asked.** One encode serves them all, so the stream codes
  what they have in common; granting one seat's capability would hand the
  others a stream their decoders were not built for.
- **The base flag is set on every declaration and means nothing.** Counting
  it as a capability the pipeline does not emit reported a refusal on every
  ordinary request, which only a live run showed.
- **A host reports what it could not do, not what it guessed a peer could
  not.** D11 said a seat that cannot decode the session's codec is
  disconnected by the host; a peer is the only party that can tell its
  decoder failed, and it raises an error of its own when it does. The
  decision is amended and the phase gate rewritten to the half a host can
  actually know.
- **Two messages a peer sends in the first second of an ordinary session
  were undocumented**, and both turned up by logging every opcode once
  rather than by reading: a decode-latency report whose arguments are
  transposed against the host's own, and the flag that turns per-frame
  timing on. See [01 §11.1](01-protocol.md).

- **The trait paid for itself here.** One generic loop already drove two
  backends; adding a second codec was selection, not a pipeline.
- **A guest that declared H.264 decoded the HEVC stream, and that proves
  less than it appears.** The client used for the run sniffs the first
  parameter set and reconfigures its decoder. A peer without that sniff
  builds the decoder it declared and fails every picture, which is the same
  failure this project has already spent a day on from the other side. The
  refusal path is still required.

## 5: encoder and Gate A (closed 2026-08-18)

**Added**

- Vendored codec headers under `third_party/nvcodec/`, and the encoder FFI
  generated from them into `lowlat-encode`. No crate dependency is added.
- `lowlat-common::dynlib`: opening a shared library at runtime and resolving
  symbols from it, one implementation per platform.
- Loading the encoder runtime, with the interface version checked once at load.
- Loading the compute runtime, enumerating devices by bus address, and
  retaining a primary context.
- Opening an encode session against that context, and querying what the
  hardware will actually do.
- Configuring the encoder for low latency, with the colour description the
  wire requires, and changing its bitrate live.
- Registering an input surface, submitting a picture, and collecting the
  encoded access unit.
- Vendored display headers under `third_party/libva/`, their bindings, and the
  second backend's runtime loading, display binding and profile query.
- The second backend's capability query, encode configuration, surface pool and
  context.
- A bit-level writer for parameter sets: exponential-Golomb, fixed-width
  fields, trailing bits, and start-code escaping.
- The sequence and picture parameter sets themselves, carrying the colour
  description one backend has no other way to state.
- The second backend's encode path: a picture is submitted, the parameter sets
  and the slice header travel with it as packed headers, and a finished picture
  is collected as a probe rather than a wait.
- Live bitrate change on the second backend, carried with each picture, so it
  reinitialises nothing and forces no refresh.
- `lowlat-capture`: the synthetic frame source, planar 4:2:0 with a moving bar
  and a static colour block, and the frame type both encode backends take.
- Upload paths on both backends, each writing a frame into its own input
  surfaces at the surface's own stride.
- `scripts/check-encoded-frames.py`, which decodes a dump and checks each
  picture against the frame index that produced it.
- The encoder trait, and one shared collect result, with both hardware
  backends implementing it and one generic loop driving both.
- Predicted pictures on the second backend: reference bookkeeping, the
  slice header for both picture kinds, and parameter sets that travel
  with a refresh rather than with every picture.
- The encoded-frame pool: fixed slots, one copy per frame however many
  guests take it, and a hold per guest that releases itself.
- `lowlat-common::sync` made public, so a second crate building a
  cross-thread handoff shares the shim the model check swaps out rather
  than keeping a second copy in step.
- The per-guest delivery gate: the window ceiling, the skip-until-keyframe
  latch, the running-maximum retest, and a throttled global keyframe.
- The video packetiser: a stream's fixed facts, the ten-byte header ahead
  of each access unit, and the message the send ring takes.
- The initialization parser in the core: the eight-key body, its sentinels
  and its flag bits, allocation free.
- Session negotiation in the host: the five-second deadline, the encoder
  configuration message, and the encode-latency and generation cadences.
- The bitrate budget: a ceiling divided by the guests on a stream, the
  minimum across their controllers, and a deadband before reconfiguring.
- Two-channel ring geometry per guest, sized from the largest frame the stream
  can produce, and the control channel a guest declares itself on.

- The encode loop: one capture and one encode serving every guest, the seats
  guests take on it, and the daemon wiring that starts it.
- The two cadences a stream owes its peer, sent from the guest that carries
  them: the encode latency every thirtieth frame, and the encoder generation
  once, on the frame after the encoder is ready.
- `lowlat-host::timing`: per-stage percentiles, recorded as a store into a
  fixed ring and sorted only where a report is asked for.

- A guest's refresh request is honoured: a peer that cannot decode asks for a
  picture with no history behind it, and the request now reaches the encoder
  through the gate's throttle.
- Live diagnostics on a streaming guest: what it declared, what it is being
  sent, and what it is still sending back.

- A peer that says it is leaving is taken at its word: the control channel
  carries the notice, and the seat, the port and the share of the bitrate
  budget come back at once rather than two minutes later.

- The video header's third flag bit is the colour depth, not a keyframe
  marker, and we no longer set it.

- The refresh picture's cost, measured at each quantiser floor, as a test
  rather than as a remembered figure.

- A band of unpredictable detail in the synthetic source, off by default, so a
  frame can be made large enough to need more than one fragment.
- The frame rate is declared to the encoder, which is what a bitrate is spent
  at and was never being said.

**Notes on the frames that never fragmented**

- **Every message we had ever sent fit in one fragment**, so the fragmenting
  path, a peer's reassembly and the window arithmetic had never met a message
  that had to be split. Resolution does not fix it: a bar on a flat field is
  trivially compressible at any size. The source now takes a band of detail
  derived from the frame index, which an encoder cannot predict from the frame
  before it.
- **Off by default, and that is deliberate.** Every latency figure and every
  refresh size on record was measured against the flat picture; content that
  changed underneath them would invalidate them silently.
- **It found a defect on its first run.** The stream ran at exactly twice its
  configured rate at every setting. The encoder was never told the frame rate,
  so it budgeted bits for its default of thirty frames a second and received
  sixty. A congestion controller actuating through that is wrong by the same
  factor and would push a path into loss while believing it was inside budget.
  The flat picture could never have shown it: at a tenth of a megabit nothing
  was near the target.

**Notes on a burst that never existed**

- **The vendor backend's 2.4 MB refresh was a length, not a picture.** A
  collect racing the driver reported a size the encoder had not written; the
  same picture held 651 bytes. The race was found and fixed the following day
  and the plan paragraph was never revised, so a fixed defect stood as a gate
  condition. Measured now: 651 bytes against a raw frame of 3110400, under a
  thousandth.
- **The floor is the only bound that moves anything.** A quantiser ceiling and
  an initial quantiser were both swept and neither changed the refresh or the
  quantiser it was coded at, so neither is configured.
- A number nobody re-measures is a memory. This one is a test now.

**Notes on the flag that was not a keyframe**

- **A peer built a ten-bit decoder for our eight-bit stream and failed every
  picture**, on one decoder family out of four. We set that bit on every
  keyframe because this project's own protocol document called it a keyframe
  flag and argued that setting it was more informative and free.
- **The evidence against that reading was already in the same paragraph.**
  Across 4883 recorded video messages the flags byte was identical on every
  one, including the two whose first unit was a parameter set. A host that
  never sets the bit on its own keyframes is not describing keyframes with it.
  The document noticed the pattern, concluded that peers are unreliable about
  a keyframe flag, and then licensed us to set it anyway.
- **Only one decoder family reads it**, so three rendered our stream happily
  and the fourth reported a decode error rather than a mismatch. That is what
  made it look like a defect on the peer's side.
- Keyframes are now classified from the bitstream and from nowhere else. The
  classifier used to check the bit first, which would have called every
  ten-bit predicted frame a keyframe.

**Notes on the first stock client to render our frames**

- **The session was keyed from the media key alone**, discarding the four-byte
  nonce prefix that follows it, so every record we sealed was undecryptable by
  the peer and every record it sent failed our tag check. It presents as a path
  that establishes and then carries nothing, which is indistinguishable from a
  loop that was never wired up. The constructor used documents itself as being
  for fixtures, and the seam was its only non-fixture caller.
- **No test could have caught it**, and that is worth stating rather than
  regretting: every test builds both endpoints the same way, so the two agreed
  with each other and proved nothing about the prefix.
- **A peer builds one decoder from what it declared** and never switches on
  what arrives, so a guest asking for a codec this stream does not produce
  fails every frame and reports a decode error rather than a mismatch. Said
  plainly in the log now.
- **A peer that cannot decode asks for a refresh, and we were dropping the
  request.** It was parsed and thrown away, so the only recovery a peer has was
  dead against us.
- **Every frame we have sent fits in a single fragment**: median 129 bytes,
  largest 868, over four hundred access units. The multi-fragment path is
  covered by tests and by the corpus comparison and has never met a real peer.
- **Nothing in signalling reports a peer closing a session it was using**, but
  the peer itself does, on the control channel, and we were ignoring it. The
  seat, the port and the share of the bitrate budget were held until the media
  path's two-minute liveness deadline noticed, which is what made repeated test
  connections exhaust capacity.

**Notes on the timing, and the loop shape it forced**

- **The loop had to be restructured before it could be measured.** It
  submitted a frame and then waited for it, which is serialised by
  construction: nothing prepares the next frame while the hardware works, and
  the pipeline caps at one frame per encode however fast the encoder is. It
  now has two deadlines -- a poll for finished pictures and a frame clock for
  new ones -- so an encode overlaps the acquire and submit behind it and a
  picture leaves within a poll of being ready.
- **The measurement is what showed the difference is real**, and it is the
  arithmetic rather than the frame rate that carries it: stages sum to 10.670
  ms across a 2.665 ms interval unpaced, and holding one picture in flight
  instead of four collapses that to 3.064 ms of stages inside a 3.066 ms
  interval.
- **A stamp per picture, not one for the loop.** With more than one picture in
  flight the one that comes back is not the one that went in last, so a single
  stamp would report the wrong frame's latency for every frame after the
  first.
- **Percentiles, never averages**, and nearest rank rather than interpolated,
  so the figure reported is one an actual frame took. Its own test uses two
  slow samples in a hundred rather than one, because one lands exactly on the
  p99 boundary and says nothing either way -- the sort of check that looks
  like a measurement and is an arithmetic accident.

**Notes on the encode loop**

- **The loop is written against the encoder trait**, so the second backend is
  a construction change rather than a second loop, and the tests drive the
  same code through a fake encoder with no device and no hardware latency.
- **A seat has four states and each transition has one owner**, which is what
  keeps the handoff lock free. The loop promotes a claimed seat at the top of
  a frame, before the gate runs, so the guests a frame goes to are fixed for
  that frame and a guest arriving mid-frame waits for the next one rather than
  being handed a predicted frame it cannot decode.
- **The loop empties a leaving guest's ring, and only the loop can.** The
  guest stops touching it before marking the seat, so a push already in flight
  lands after that; every index dropped instead is a pool slot that never
  comes back, and one leak per session exhausts a host.
- **A frame a guest did not get is a broken reference chain whatever the
  reason.** Three ways to lose one, and each latches the guest and reaches the
  refresh that recovers it: the room test refusing, a publish ring that is
  full, and no pool slot free. The last needed a new entry point, because the
  pass that would otherwise ask for the refresh is the one that could not take
  a slot. Removing any of the three fails its own test and no other.
- **`publish` reports which rings took the frame, not how many.** A count
  leaves the caller knowing a frame was lost and unable to latch the guest
  that lost it, which is the silent form of the failure the gate exists to
  prevent.
- **The pool is deliberately smaller than the guests could hold between
  them.** Sizing it so exhaustion is impossible costs a slot per guest per
  queued frame at the width of the largest frame a window can carry, which is
  tens of megabytes for guests that need none of it. Exhaustion is back
  pressure with a defined answer instead.
- **The send ring counts bytes now**, because the rate controller's peak is
  tracked from measured throughput and a controller fed zero collapses to its
  floor on the first congestion rather than to a fraction of what the path was
  carrying. Mebibits per second over an interval of at least half a second,
  which is also the period the controller increases on.
- **The gate's ceiling is the divided rate, not the configured one.** A second
  guest halves both what a guest may send and the window it is measured
  against.
- **The encode latency belongs to the stream, not to a guest.** One encode
  serves them all, so they all waited the same time for it; each guest folds
  the same figure into its own smoothed value because the cadence that reports
  it is per guest.
- **The announced generation and the one in every video header are read from
  one place**, so they cannot disagree. A peer told one number and shown
  another would be tracking a reference chain that does not exist.
- The host-mode message goes out before the first frame. It is thirteen bytes
  with no body, a peer stores it and gates nothing on it, so sending it costs
  less than being wrong about that.

**Notes on the ring geometry and the control channel**

- **The control channel was not attached at all**, so a peer's declaration was
  counted as unhandled and dropped while the group acknowledgement reported
  zero for that channel for the life of the session. A peer therefore
  retransmitted its declaration until it gave up, and nothing above could see
  the message that decides whether a guest is streamable.
- **The slot width is the fragment width, so it is also the datagram width.**
  A ring sized wider than the datagram floor does not gain headroom; it emits
  datagrams no probe has justified, and a peer that cannot take one discards
  the whole datagram rather than truncating it. The previous width put every
  full fragment 207 bytes past the floor, which nothing noticed because no
  message long enough to fill a fragment had ever been sent.
- **The video ring is the peer's ring depth, which is the gate's top ceiling.**
  Those two numbers have to be the same or a frame the gate admits is refused
  by the ring it is admitted into, and the test says so rather than the
  constants agreeing by coincidence.
- **The largest frame that fits is four bytes short of the arithmetic**, since
  the length prefix rides in the first fragment.
- **A take that does not fit does not consume the message.** The channel only
  advances on a completed take, so the same message would be read again every
  pass at full speed. It ends the attempt with its own outcome instead.
- Nothing is attached for video receive. Video is host to guest only, and an
  unattached channel acknowledges zero, which is the truth about a channel the
  peer never sends on.

**Notes on the bitrate budget**

- **Two aggregations compose and they do different jobs.** Each guest's ceiling
  is the configured rate divided by the guests on its stream, which bounds what
  the host can send in total; the rate applied is the minimum of what their
  controllers return, which bounds it to what the slowest path carries. Each
  has its own test, and breaking either fails only its own.
- **The slowest guest does pull everyone down, and that is intended.** The rate
  is what the transport can actually carry, and sending a guest more than that
  produces loss rather than quality. What the slow guest must not do is break
  the others' streams, and it cannot: delivery is decided per guest by the
  gate.
- **A guest arriving and the operator changing the rate are the same event.**
  Both move a ceiling, and a controller has to be told rather than discovering
  it, because the rate it is holding may already be above the new one.
- **The tick is the frame.** The controller's periods are counted in ticks, so
  at sixty a second its thirty clean ticks are half a second. Ticking it from a
  timer would silently change what those numbers mean.
- **The deadband is what stops a reconfigure per frame.** Removing it fails its
  test, which is the point of having one for a behaviour whose absence is
  otherwise invisible.

**Notes on session initialization**

- **The recorded initialization is parsed by the code that will meet a real
  one.** The replay finds the message a stock client actually sent, runs the
  parser on it, and checks that argument 0 really is the body length. A fixture
  we wrote would only prove the parser agrees with the writer.
- **Two of the fields are sentinels, not measurements.** A maximum size of
  60000 means no limit and a resolution of zero means no preference; a host
  taking either literally tries to encode a picture nobody asked for.
- **Only the version is mandatory.** Everything else defaults, and unknown keys
  are ignored rather than refused: peers send different objects, and requiring
  a shape refuses them over fields nothing reads.
- **A body that will not parse leaves the guest on the clock** rather than
  admitting it or abandoning it early. It is the same position as a guest that
  has not spoken, and the deadline already covers that.
- **Time is a parameter, as it is in the core.** Both this and the delivery
  gate previously took a clock reading, which made two of their tests unable to
  reach the case that mattered: nothing could advance five seconds, or half a
  second, without sleeping. The deadline and the keyframe throttle are now
  driven by a millisecond figure, and both tests check the far side of the
  interval rather than only the near one.

**Notes on the packetiser**

- **Parsing proves we can read a peer; re-emitting proves a peer could read
  us.** The corpus replay now takes every recorded video header, re-encodes it
  with our own writer, and requires the bytes back byte for byte -- 4883 of
  them. It then reframes the message and requires the fragment count to match
  what the recording actually used. A field written at the wrong offset, in the
  wrong endianness, or with the rotation off by one fails there rather than in
  a client that renders nothing and says why.
- **Shown capable of failing.** Writing the rotation zero-based, which is the
  documented trap, fails the comparison against the recording.
- **Almost nothing about a video header is per frame.** Dimensions, rotation
  and the generation counter are fixed for a stream and only the keyframe flag
  moves, so the packetiser is a value that outlives a frame rather than a
  function taking six arguments that could each be got wrong per call.
- **The generation counter moves only on reconfiguration**, never per frame,
  and a bitrate change is not a reconfiguration: it neither reinitialises the
  encoder nor changes what a decoder must do. A test frames fifty pictures and
  requires the counter not to move.

**Notes on the delivery gate**

- **The cascade is the invariant and the latch is how it is kept.** A guest
  that misses one frame must miss every frame until a keyframe. Delivering a
  single dependent frame across the gap breaks the reference chain silently:
  the decoder keeps going and produces progressively wrong output rather than
  failing, which is the gray-frame failure. The regression test starves a
  guest, drains its window completely, and asserts every predicted frame is
  still withheld -- it fails the moment the latch is removed.
- **The wrong thing is unsayable.** There is no operation that withholds one
  frame without marking the guest pending, and a caller is told only which
  guests take the frame, never which were withheld from. An interface that
  exposed the other half would eventually have it called.
- **A skipping guest is retested against the largest frame the session has
  produced**, not the frame in hand. Testing against the frame in hand lets a
  guest out of the cascade on a small predicted frame, whereupon the keyframe
  it actually needs does not fit, the throttled grant is spent, and every guest
  pays the spike for a recovery that did not happen. Its own test fails, and
  only it fails, when the comparison is swapped.
- **A joining guest starts pending**, which is what produces its join keyframe.
  Nothing separate arranges one: a guest that has received nothing is in the
  same position as a guest that has fallen out of the chain, so it is the same
  state rather than a second one to keep in step.

**Notes on the collect block**

- **Reading one field wrongly is invisible; reading four is not.** The block
  is audited on every hardware run rather than trusted: the picture kind
  against the one refresh that was asked for, the frame index against the
  collect order, the quantiser against the range the codec has, the structure
  against a whole frame, and the length against the last byte that was
  actually coded. A block read at offsets the driver did not write does not
  land on five right answers at once, and each of them is something the pool
  or the packetiser is about to depend on.
- **The length assertion is the regression test for the race above**, and the
  slice count is its early warning. The count is the more sensitive of the
  two, so it is checked on every picture rather than only where it failed.
- **What was measured and proved nothing is gone.** The macroblock counts and
  the timestamp echoes stay zero under this configuration, and a field that
  cannot move cannot witness anything.

**Notes on the frame pool**

- **The refcount is the only thing that says a slot is reusable**, and it
  is the first cross-thread handoff in the workspace outside the shared
  primitives, so it carries phase 0's obligation: model checked under
  `loom`, and **shown capable of failing**. Weakening the release on a
  guest's decrement and the acquire on the producer's search makes `loom`
  report a causality violation on concurrent access to the frame storage;
  restoring them makes it pass. A model check that cannot fail proves
  nothing about the orderings it is supposed to be exercising.
- **The count is raised before any index is pushed.** Raising it after
  would let the first guest finish and take the slot to zero while later
  guests were still being handed the same index, and the producer would
  then be free to overwrite a frame nobody had sent yet. A ring that
  refuses the index gives its hold straight back, or the pool bleeds one
  slot per congested guest until it stops entirely.
- **One place releases the writer's own hold.** Publishing and abandoning
  both end in the same drop, so neither path can release twice -- which
  the first version did, and which handed slots back while a guest still
  held them.

**Notes on predicted pictures**

- **A refresh happens on request, or when there is nothing to predict
  from.** The second half is not a special case for the first picture; it
  is the same rule, because a reference we do not hold is one we cannot
  point at. That is what makes the refresh request meaningful on this
  backend at last, and with it the gate asking for zero keyframes across
  a bitrate change becomes statable: a backend that refreshed every
  picture would have satisfied any keyframe assertion trivially.
- **The reference is named twice and both are load bearing.** The slice
  points at it, and the picture parameters list it separately. A picture
  missing from that list is one the driver is entitled to release, and it
  will, while the slice still points at it.
- **The counter widths are exercised at a real value rather than zero.**
  They size fixed-width fields in every slice header, so a width the
  writer and the sequence set disagree on shifts every field after it.
  Zero would also wrap the frame number every sixteen pictures, which
  hides the question rather than answering it.

**Fixed**

- **The collect asked the driver not to wait, and the driver answered
  anyway.** `NV_ENC_LOCK_BITSTREAM::doNotWait` neither is ignored nor reports
  a busy lock: set, it returns success on a block the driver has not finished
  writing, with the coded bytes in place and the length not. A refresh picture
  came back claiming megabytes it had never coded, and the slice count came
  back as noise. Both were taken for driver defects for a day; they are one
  race, and it was ours. **A flag that is ignored is harmless and invites a
  retry on a newer driver; a flag that answers wrongly must never be set.**
  Clearing it costs nothing measurable -- the lock takes the same 0.7 to
  1.8 ms either way, and the caller is still never parked, because what gates
  the lock is a completion marker rather than the flag.
- **The quantiser floor was configured but never applied.** It was added to
  the configuration block, documented, and given a default, and nothing ever
  wrote it to the rate controller. The change that added it was verified by
  checking the encoder still encoded, which it did either way: a check that
  cannot distinguish the two states proves nothing about which one holds. It
  is applied now, to refresh and predicted pictures alike -- a floor on the
  predicted ones only would leave the largest picture in the stream, and the
  one that matters most for delay, unbounded.

**Notes**

- **A picture is read from one surface and reconstructed into another, and the
  two are never the same.** The interface takes a surface at the start of a
  picture and a second one in the picture parameters, and it is tempting to
  pass the same identifier to both, because for a stream of independently
  coded pictures there is no reconstruction to keep. That is wrong: as the
  driver takes a surface into its reference store for the first time it
  releases the buffer backing it and allocates a replacement, and the pointer
  it encodes from was captured at the start of the picture. It then encodes
  from freed memory. The first picture tends to survive, because a replacement
  allocated immediately after a release usually lands on the same block, so
  the failure presents as an intermittent fault a few pictures in with nothing
  in the call chain naming a surface. Two pools, paired by index, and the
  question does not arise. The context test asserts the pools are disjoint.
- **The bitrate does not travel in the sequence parameters.** That structure
  has a field for it, and one driver never reads that field; it takes the rate
  only from a separate rate-control parameter, and silently runs on its own
  default otherwise. The field is still filled because another driver does read
  it, but the rate-control parameter is what makes it true. This is what the
  congestion actuator will drive, so a rate that is quietly ignored would have
  been discovered much later and at much greater cost.
- **The source's content is a function of the frame index, and that is what
  makes an encoder checkable.** A bar whose left edge is `index * step` can be
  found in a decoded picture by a checker that shares nothing with the
  producer but the frame number, with an independent decoder in between. That
  catches what a structural check cannot: a wrong upload stride shears the
  picture, a wrong plane offset moves or destroys the bar, and an off-by-one
  in ordering shows as a bar one step out -- all of which otherwise produce a
  stream that parses, decodes, and reports the right resolution. The two
  chroma components of the static block deliberately differ, because equal
  ones survive being written in the wrong order.
- **Noise would have been the wrong content.** It is incompressible, so every
  frame arrives at the rate ceiling and nothing about rate control behaves as
  it will in production; it cannot be checked without reproducing the exact
  generator, which lossy coding defeats anyway; and it offers motion search
  nothing to track, so every picture is effectively intra and the predicted
  path is never exercised. Worth having later as a worst-case size stress, not
  as the default.
- **One input surface per in-flight picture, on both backends.** One surface
  shared across a queue is overwritten while the hardware is still reading it,
  so the encoder emits the newest content under an older picture's timestamp:
  output that decodes cleanly and is wrong, with no error anywhere.
- **Parameter buffers are the caller's to release.** They are read while the
  picture is being assembled and are not consumed by it, so the eight a picture
  carries accumulate for the life of the context until they are destroyed
  after the picture closes. They are released on the failing paths too: a call
  that got far enough to return a status has already read them.

- **The vendored headers are pinned to an old interface version on purpose.**
  Every encoder structure carries a version stamp taken from the header it was
  compiled against, and the compatibility runs one way: a newer driver accepts
  an older stamp, an older driver rejects a newer one on every call and reports
  only that the version is invalid. So the header chooses the binary's minimum
  driver. Pinning to the newest available would have floored us above what
  current distributions ship. Every feature the backend needs was checked
  present in the older header before the pin was taken.
- **The bindings are generated, and committed rather than built.** Generated,
  because the structures are version-stamped and bitfield-heavy and a
  hand-transcription error is not a compile error but a runtime status code
  with nothing pointing at its cause. Committed, because a build script would
  put a C toolchain on every build machine and in continuous integration, which
  installs nothing today. The generated output carries its own gate: forty-two
  compile-time assertions of size, alignment and every field offset, so
  building is the check.
- **Codec and preset identifiers cannot be linked against.** They are
  file-static constants in the header, so no exported symbol exists for any of
  them, and a generator renders each as an extern static -- a reference that
  can never resolve. They are emitted as constants instead, produced from the
  header text so that nothing is hand-copied.
- **A group-level lint allow loses to an explicitly configured lint**, on
  either side of the command line. Allowing the whole lint group over generated
  code left two hundred errors standing; the entries are named individually.
- **No function is declared in the generated output.** The libraries are opened
  at runtime, so an extern block would turn a missing driver into a failed
  start instead of a missing backend.
- **The loader lives in the common crate, not beside its first caller.** It is
  the piece that differs per platform while everything above it does not, and
  that crate is the only one in the workspace containing `unsafe`, which keeps
  that obligation in one auditable place.
- **Symbols resolve eagerly and privately.** Eagerly, so a library whose own
  dependencies are missing fails at open where a caller can fall back, rather
  than at the first call through a function pointer. Privately, because this
  ships inside a shared library loaded into other processes and publishing a
  vendor runtime's symbols can capture lookups never meant for us.
- **Both loader tests were shown capable of failing.** Making the open return
  nothing fails four of the five; making every symbol resolve fails exactly the
  one written to catch it, and no other. A pair that cannot both pass under a
  broken implementation is the point.
- **The compute device is selected by bus address and a miss is an error.** A
  machine with two GPUs has the frame source on exactly one of them, and
  encoding on the other moves every frame across the bus, which is a readback
  under another name and which section 4 of the host document requires to be
  chosen rather than discovered. There is no fallback to another device,
  because that failure would surface as a latency figure rather than as an
  error. The address is read at construction and never stored: enumeration
  order is not stable across driver reloads and neither is which card drives
  the display.
- **The hardware settled the phase's open question: there is no asynchronous
  completion on this platform.** The capability reports absent for both codecs,
  so a completion object cannot be waited on and the collect has exactly two
  honest options: the non-blocking form of the bitstream lock, or a compute
  event recorded on the encoder's own stream. A blocking collect padded with
  queue depth is the third option and is the one to avoid, because it converts
  "the encoder fell behind" into "the pipeline thread is stopped", which is the
  one moment it must not be. The gate item that requires a non-blocking poll is
  therefore load bearing rather than defensive.
- **Live bitrate change is supported, so the congestion actuator can exist.**
  Asked rather than assumed, because the only actuator the design has would
  otherwise be unimplementable and the gate that counts keyframes across a rate
  change could never pass.
- **The encoder accepts packed colour formats directly.** That is the internal
  conversion the pipeline exists to avoid, and its availability is exactly why
  the rule against it has to be explicit: it is the easy path and it is
  measurably worse. The planar format the conversion targets is accepted too,
  which is what makes the rule followable.
- **The configuration starts from the preset and overrides only what is
  required.** Building one from zero means silently accepting a default for
  every field nobody thought about, and the fields nobody thinks about in an
  encoder are the ones that add a frame of latency.
- **No B-frames, though the hardware offers up to seven.** Every one of them is
  reorder delay: latency paid on every frame to save bits on some of them,
  which is the wrong trade for this product. Output order is pinned to capture
  order for the same reason.
- **One frame of rate-control buffer.** A larger one lets the encoder smooth
  bitrate across frames, which is precisely the queueing this pipeline exists
  to avoid; those bits arrive late rather than not at all.
- **Keyframes are never scheduled.** The interval is set to infinite, so one is
  produced when the delivery gate asks and at no other time. A periodic
  keyframe on top of a throttled on-demand one is bandwidth spent to a
  timetable rather than to a need.
- **Parameter sets repeat on every keyframe.** A guest joining mid-stream is
  then decodable from the next keyframe alone, with no separate out-of-band
  step that can be got wrong.
- **The reconfigure clears both the reset and the keyframe flags.** Either one
  turns a rate change into a visible discontinuity, and congestion moves the
  rate many times a minute.
- **The initialisation block does not keep the pointer it was given.** The
  interface copies the configuration during the call, and the block it named is
  a local about to be moved into the returned value, so retaining it would
  leave a dangling pointer in a structure that is reused on every reconfigure.
- **The second backend pins its headers the opposite way round, and for a
  reason.** The codec interface stamps a version into every structure and an
  older driver rejects a newer stamp, so that pin has to be low. This one has
  no stamp, passes buffer sizes explicitly at every call, and grows its
  structures by appending, so a driver older than the header reads the prefix
  it knows. Compiling against a header older than the installed runtime is the
  safe direction either way; only the reason differs, and writing down which
  reason applies is what stops the next person applying the wrong rule.
- **Cropping is measured in chroma samples, not pixels.** A coded picture is a
  whole number of macroblocks, so 1080 rows are coded as 1088 and eight rows
  are cropped -- but the field takes four, because each unit is two rows at
  4:2:0. Writing pixels crops twice what was intended, on every decoder, and it
  presents as a capture bug rather than as a parameter-set one.
- **The parameter-set tests check structure, not meaning, and that distinction
  is worth keeping visible.** They agree with the writer because both came from
  one reading of the standard, so they would agree just as well if that reading
  were wrong. Nothing yet proves a decoder reads the colour description as
  intended, and a parameter set alone cannot be used to find out: a decoder
  reports nothing about a stream containing no picture. The check arrives with
  the first frame this backend encodes, and the dumper that will perform it is
  in place rather than left to be remembered.
- **One backend has nowhere to put the colour description.** Its sequence
  parameters carry a single aspect-ratio flag and no colour fields at all,
  where the other takes primaries, matrix, transfer and range as ordinary
  structure fields. Since the description is required and not optional, that
  backend has to write its own parameter set and hand it over as a packed
  header. This is why the packed-header attribute was worth asking about, and
  why the answer only arrived by looking at the structures rather than at the
  capability.
- **Start-code escaping is the kind of fault that arrives with content.** A
  payload may not contain a start code, so a run of two zeros followed by a low
  byte needs a marker inserted. Omit it and the stream decodes correctly until
  the day the encoded data happens to contain the pattern, which attributes
  itself to anything but the writer. Every byte that can end a start code is
  covered by a test, and the zero run restarts after each insertion.
- **The parameter-set writer is testable without hardware**, because the coding
  is fixed by the standard rather than by a vendor. Its expectations are the
  standard's own code table written as bit strings, not values captured from a
  device, so they can be checked by eye. Both halves were shown capable of
  failing: reversing the bit order fails four of the eight, and removing the
  escaping fails three, and no test overlaps both.
- **The quantiser floor is a latency control and reads backwards.** A lower
  floor lets the encoder spend more bits on a frame, and more bits is a larger
  frame, more packets, and longer in every queue between here and the far side.
  Below about five those bits buy nothing the eye resolves, so they are spent
  purely on delay. The setting with the *higher* floor is therefore the
  lowest-latency one, which is the opposite of how a quality knob reads, and it
  is the default here because latency is this product's first goal.
- **An unsupported attribute reports a sentinel, not zero.** Reading the
  interface's not-supported marker as a bit set makes every bit read as set,
  which turns "this device does nothing" into "this device does everything".
  Folded to zero at the boundary, once, rather than at each use.
- **What a driver accepts is not what it requires.** The packed-header
  attribute says which parameter sets the driver will take from us, and reading
  it as which ones we must supply is the same capability-for-behaviour mistake
  that a renderer's format list invited earlier in this phase. Whether the
  driver emits them unasked is settled by encoding a frame and looking, not by
  an attribute. The accessor is named for what it answers.
- **A profile is not an encoder.** A device may decode a codec and not encode
  it, and both are entry points against the same profile, so the query asks for
  the encode entry point specifically. The test asserts the refusal as well as
  the answer: a profile the driver cannot encode must come back empty, or the
  positive result proves nothing.
- **Generated code satisfies the safety lint rather than being exempted from
  it.** Trailing-array helpers perform unsafe operations inside unsafe
  functions, which the workspace denies. The generator now wraps them, which is
  a flag; adding the lint to the module's allow list would have been a flag
  too, and would have quietly widened what the crate permits.
- **There is no way to learn a picture is finished without waiting for it.**
  Two mechanisms were tried and measured. The interface's own no-wait flag is
  documented for exactly this case and is ignored by the driver. A completion
  marker recorded on the encoder's own stream does gate -- most polls in a
  burst come back not-ready -- but it passes before the bitstream can be
  retrieved, because the encode runs on a hardware engine rather than on that
  stream. What the marker does buy is the half that matters: a caller with
  nothing ready gets an answer in about 300 ns instead of being parked for a
  frame. The phase gate was narrowed to that, and the retrieval cost recorded
  as a number.
- **A stream handle is not a pointer to a stream.** The encoder's stream setter
  takes the address of a handle, and passing the handle makes the driver
  dereference it as memory. It faults inside the driver with nothing pointing
  back at the call site, which is the worst diagnostic shape available.
- **Field declaration order is load bearing when fields own driver objects.**
  Fields drop in declaration order, and the session owns the compute context;
  a stream destroyed after its context has been released is a use-after-free.
  The encoder therefore declares its stream and markers first and its session
  last, and the comment says why, because the next person to add a field will
  not guess it.
- **The no-wait collect is documented and not implemented.** The interface
  states that its no-wait flag returns a busy status when a picture is not
  ready, explicitly including the synchronous mode that is the only mode this
  platform offers. The driver ignores it: four collects for four pictures, not
  one busy status, and the slowest collect equal to one picture's encode time.
  A genuinely non-blocking lock spun in that loop would report busy hundreds of
  times. **The phase gate for a non-blocking collect is therefore not met by
  this path**, and is met instead by recording a completion event on the
  encoder's own stream and querying it, which is the next piece of work. The
  measurement is kept as a test rather than deleted, because it is the evidence
  that the cheap path was tried and does not work, and because a driver update
  could change the answer.
- **Nothing was allowed to pass by lowering the bar.** The obvious repair when
  the assertion failed was to relax it. That would have made the gate item pass
  against exactly the behaviour it exists to reject, so the assertion was
  replaced by a recorded number and the gate left open.
- **The test bug that hid the finding is worth naming.** The first version
  polled once to time it, then drained a full queue's worth, having already
  consumed one picture; it waited forever for a frame that could not arrive.
  The symptom was a hang, and the temptation was to treat the hang as the
  finding. The actual finding was one layer down and only visible after
  instrumenting the status the driver returned.
- **The selection test proves itself the same way the loader's does.** On a
  machine with one compute device, matching the display's address cannot
  distinguish a correct implementation from one that ignores the address
  entirely. What distinguishes them is the second assertion, that an address
  belonging to no device is refused: an implementation returning the first
  device regardless would satisfy the first check and fail that one.

## 4: signaling (in progress)

**Added**

- `lowlat-crypto`: credential generation, key material decoding, and the only
  source of randomness in the workspace.
- The admission seam in `lowlat-host`: register an attempt, add a candidate,
  approve returning host credentials, end a connection, and an event queue the
  application drains.
- `lowlat-kessel`: the connect URL, the message set, and a transport with one
  reader and one writer over a queue, so producers never touch the socket.
- The host advertisement, and a runnable endpoint that publishes a host into the
  discovery listing and holds the connection open.
- Reconnection with bounded exponential backoff and jitter, re-registering and
  re-advertising on every connection rather than only the first.

**Notes**

- **Entropy gets its own crate, below the core so the core cannot reach it.**
  The core owns no generator by construction and everything above it needs one:
  a session key, a check password, the seed a transaction identifier derives
  from. Until now every one of those was a constant supplied by a fixture, which
  is correct for a test and is not a source. One audited crate is the
  alternative to scattering it into whichever crate happened to need it first.
- **A generator that is not generating passes every length check**, so the test
  that matters asserts two draws differ rather than that one is the right size.
- **Credentials never render their contents**, whatever the format string, and
  a test asserts it. A credential reaches a log by accident, and the accident is
  worth making impossible rather than unlikely.
- **The advertisement's field order is pinned by a test.** A strict parser on
  the far side is entitled to care, and matching the order costs nothing here
  while being invisible to find later.
- **`app_v` is a string even though it holds a build number**, and a schema that
  types it as a number is wrong about the wire. Named test.
- **A candidate's `ip` is a string and its `port` is a number**, with exactly
  three booleans after them. Transposing the pair produces a candidate a peer
  accepts and silently ignores, which is the worst failure shape available, so
  the layout carries a named test rather than a comment.
- **The query hangs off exactly one root path.** Without the path the request
  line is malformed and the edge answers 400 rather than upgrading; with two the
  service has no such route. Named test, because the failure is a status code
  with no body and nothing that names the cause.
- **The credential is longer than the key.** The media key field carries far
  more material than the cipher consumes, and only its leading portion is key
  and nonce prefix. A validator written to the key's length rejects every real
  offer.
- **Both directions key from the host's material.** A client that supplies its
  own is signalling support, not proposing a key; the session is encrypted with
  what the host returns when it approves.
- **Exactly one TLS provider is chosen here**, rather than left to feature
  unification, which resolves to none and panics inside the TLS stack at the
  first connection. That reads as a crash rather than as a configuration gap.
- **Jitter is the part of a reconnect schedule that matters.** Without it, a
  service restart brings every host that was connected back on the same
  schedule, arriving together at exactly the moment the service is least able
  to take them. The draw is bounded below as well as above, so an unlucky run
  cannot hammer a service trying to come back. A fixed schedule passes every
  bound a growth test can state, so the test that matters asserts two schedules
  disagree.
- **The registering frame is resent on every connection, not just the first.**
  The service takes it as what associates the connection with the host, so a
  reconnect without it is a connection nobody has associated with anything.
- **A reconnect abandons what was negotiating and keeps what established.** An
  attempt still trading candidates is gone: the peer gave up when the
  connection carrying them dropped. A guest that already established never
  depended on that connection, and tearing it down because signaling blinked
  would drop a working session for an unrelated reason.
- **Silence is not a refusal.** A declined answer is a wire event the peer acts
  on at once; no answer at all leaves it connecting indefinitely, because
  nothing in the protocol reports a host that never replied. An offer refused
  on capacity was being dropped without a word, which is the worst failure shape
  available: neither side reports anything. Every offer is answered now,
  including the ones turned down.
- **"Still waiting for the host" is not a protocol outcome.** There is no
  message for it in either direction, so anything that needs to surface it owns
  the timer itself.
- **Two inbound actions were being dropped silently**: the service's close,
  whose reason is the only thing separating a bad session from an unknown host,
  and an opaque passthrough channel no schema lists. Both are reported now.
- **A keepalive without a deadline detects nothing; it only makes silence look
  like traffic.** A connection whose peer has gone stays established locally for
  as long as the kernel keeps retrying, so writes queue and nothing reports a
  fault. Found at ten hours: the socket up, bytes stuck in its send queue, a
  ping leaving every thirty seconds, no reply to any of them, and not one drop
  logged. Anything inbound now counts as a sign of life and two missed replies
  end the connection, which is the only thing that will ever notice.
- **Silence is not a stable state for a connection, and answering pings is not
  enough.** A host with nothing to say has to put something on the wire itself,
  on a schedule, because the path to the service closes an idle websocket after
  about a hundred seconds. Inbound pings are answered too, which is correct and
  was not the cause.
- **A working reconnect hid this for an hour.** The first diagnosis was that
  queued pongs were never flushed, and the connection dropping every two minutes
  was read as fixed because the host stayed in the discovery listing. It stayed
  there because it was reconnecting roughly thirty times an hour, fast enough
  that nothing above noticed. **A recovery mechanism masks the fault it recovers
  from**, so the measurement that settles it is drops per hour, not whether the
  host is visible.
- **The first regression test for it passed against the defect.** It asserted
  that an inbound ping was answered, which was true before and after the fix and
  therefore proved nothing. The test that discriminates asserts an idle
  connection transmits unprompted, and it fails in ten seconds against a client
  with no keepalive.
- **An established guest learns the peer left from the media path, not from
  signaling.** A peer that closes a session it was using does not withdraw its
  offer, so nothing arrives to say so. Without a liveness check the loop runs
  forever holding its socket, and the next guest walks to the next port; three
  connects in a row took three ports and freed none.
- **A withdrawal can overtake the offer it withdraws.** Observed: a cancel for
  an attempt arrived before that attempt's offer. Treating the cancel as a
  no-op for an unknown attempt then admits the offer behind it, spending a
  socket and a thread on a guest that has already gone. Withdrawals are
  remembered briefly so the offer behind one is refused.
- **The queue carries what the application did not cause.** Ending a connection
  is the application causing it, so it emits nothing; reporting it back
  produced a second terminal event for an attempt that had already reported
  one, and the reaping call would have looped.
- **A candidate marked `sync` is a readiness signal, not an address**, and the
  flag is a parameter of the call rather than the caller's business, because
  both ways of getting it wrong are silent. Adding one to the table spends
  checks on whatever the placeholder names, and a peer that sends a literal
  `1.2.3.4:1234` will be checked at that address. Never sending one is worse:
  a peer is entitled to withhold every real candidate until it sees one, so
  negotiation succeeds and then there is nothing to check. Approval queues the
  request without being prompted. Two named tests, both shown to fail.
- **The seam is polled, not called back.** A callback runs on our thread, so an
  application that blocks in one stalls a media loop and every integration has
  to reason about which thread it is on. A queue moves that decision to the
  caller and keeps our threads ours.
- **One socket per guest, so concurrent guests walk the port.** The socket
  punched for an attempt becomes that guest's media socket for the whole
  session rather than being handed back, so a second guest cannot have the
  configured port. Without the walk a host cannot admit a second guest at all,
  which turns the walk from a convenience into the thing multi-guest rests on.
  Named test over three guests taking P, P+1 and P+2.
- **The bound port goes back in the answer, not the configured one.**
  Advertising the port that was asked for when the bind walked produces a peer
  that answers checks and never establishes.
- **Credentials are generated at approval.** Earlier binds them to no socket;
  per registration leaks state for attempts that are never approved. Two
  concurrent guests are asserted not to share a media key.
- **A candidate that arrives before approval is kept.** Candidates trickle and
  the peer starts sending before the answer reaches it, so the early ones are
  buffered and handed over on approval. On a wide-area path one of them may be
  the only one that works.
- **The advertisement is emitted on state change, not on a schedule**, and it is
  driven by a stale mark rather than by a timer: something marks it dirty, the
  loop publishes and clears the mark. A capture appearing to show a ten second
  cadence was the layer above driving it, not the layer being measured -- the
  cadence was attributed before its cause was, and correcting that took two
  passes over the same document. Whether a host that advertises once stays
  discoverable over hours is open, and is a question for the listing rather than
  for argument.

## 3: io shell (2026-08-16)

**Added**

- `endpoint`: one object owning the connectivity engine and the session,
  classifying each datagram and reporting the sooner of the two deadlines.
- The acknowledgement cadence is labelled correctly: one the cadence produced
  carries the keepalive flag and a zeroed trigger.
- `lowlat-net`: the media socket with the full option set and the granted
  buffer readable at open, batched receive pulling a burst per syscall, and
  batched send with segmentation offload and a per-datagram fallback, the
  application send wake, the event loop that drives an endpoint over them, and
  the merged per-guest thread with its teardown.
- The bind walks forward when the configured port is occupied, so an occupied
  port delays a host's start rather than preventing it.
- `conn` retains the addresses reflexive servers report, so a caller that
  processes datagrams in batches can still ask for its own candidates.
- A second fixture endpoint that drives the namespace topologies through the
  real shell instead of a loop standing in for one. The topology matrix passes
  with it, as does a run between two machines on different networks.
- The sustained loopback soak, carrying gates 1, 2 and 4 in one harness: nothing
  lost, nothing allocated in steady state, and wake accounting as a number.
- The drain flushes a full staging batch instead of asking the core again with
  room it has already established is too small.
- The connect and teardown churn soak, counting descriptors, threads and
  resident memory across ten thousand cycles.

**Changed**

- **The wait reports which descriptor it heard from, and the pass leaves the
  other one alone.** Poll fills in the events per descriptor and the loop was
  discarding them, so every pass spent an eventfd read and a receive call to be
  told what poll had already said. An idle pass is now one syscall where it was
  three, and a pass carrying a stream is 1.94 where it was 3.

  Measured with a counting interposer on the two harnesses that already exist.
  The idle loop test is exact, because it runs ten passes on an injected clock
  with no traffic at all: eventfd reads 10 to 0, receive calls 10 to 0, polls
  unchanged at 11. The sustained loopback soak runs about 1700 passes against
  real traffic, and there the receive call falls to the 94 percent of passes
  that had something queued while the eventfd read disappears outright, since
  that harness drives the loop directly and never notifies.

  **The test is anything the wait reported, not readability alone.** An error or
  hangup bit is a condition to go and collect and is cleared by the call that
  collects it, so a pass that saw one and skipped the call would wake again
  immediately on the same unconsumed bit, for ever. That is a spin in place of a
  saved syscall, and gating on readability alone is how it would arrive.

  **The application ring is pulled on every pass regardless**, which is the one
  thing the gating must not reach. A producer can fill a ring and have its
  notify land after the wait returned, and a pull gated on the wake would hold
  that work until the next deadline.

**Notes**

- **A bind failure is not a startup failure.** The walk takes 50 ports from the
  configured one, each attempt on a fresh descriptor, because the option set is
  applied before the bind and cannot be retried on the socket that carried it.
  It stops at the top of the range instead of wrapping: wrapping lands on the
  privileged ports, where the bind fails for an unrelated reason and reports it
  as though the range were occupied.
- **The fixture endpoint is swapped, not grown.** The original loop stays as the
  reflexive server, which no shell provides, and stays deliberately the simplest
  thing that works. The endpoint under test is a separate binary owning a shell,
  so the two can be run against the same topologies and compared.
- **Signaling reaches the loop through the wake, not through a poll.** The
  fixture's rendezvous is read on its own thread and injected where the
  application's work is pulled. Polling it from the loop instead ties how fast a
  candidate is noticed to how long the loop happens to be waiting, and the loop
  waits on the endpoint's deadline -- tens of milliseconds when nothing is due.
  That delay is invisible against a peer that waits and decisive against one
  that does not, which is what made the difference in three topologies.
- **A test that passes because it is fast is not passing.** The loop that stood
  in for the shell polled every 5 ms and always punched outward first. The
  event-driven loop does not, and three topologies failed until the wake carried
  the candidate. Neither result was about the topology.
- **The churn gate's exact counts were shown to fail.** Leaking a descriptor
  per cycle takes the count from 4 to 254 over two hundred cycles, and leaking
  the guest takes threads from 52 to 252. Resident memory is the one with a
  tolerance, because an allocator holds arenas back and a plateau is not a
  slope; the two that can be counted exactly are asserted exactly.
- **A full staging batch is not a malformed emission, and treating it as one
  wedges the loop.** Staging hands back the room that is left; once that is
  shorter than the next datagram the core cannot encode into it and fails.
  Asking again unchanged returns the same failure forever, so the loop spun at
  full CPU with the stream stopped the moment a pass produced more than the
  batch holds. Two messages crossed and then nothing. The drain flushes, which
  makes the whole buffer available, and asks once more; a failure with all of it
  free is ours and the emission is dropped. **Every test that sends a datagram
  or two ran straight over this**, and so did the two-machine punch: it takes a
  sustained stream to reach at all.
- **A regression test for it has to punch first.** The first attempt queued a
  burst on one shell with a candidate and no path. Media waits until a path
  exists, so nothing was emitted, the batch never filled, and the test passed
  just as happily against the loop that spins. It proves nothing without a peer.
- **The receive buffer is the deployment's to grant, and now there is a number.**
  Ten minutes at 10009 datagrams/s on a stock kernel: 6005139 messages sent,
  6005139 received, no gaps, and **1648 datagrams dropped by the kernel** for
  want of receive buffer. Recovery carried every one of them, which is the point
  of the recovery, but the datagrams were still lost on arrival. With the
  ceiling raised the same run drops none. The request has always been logged
  against the grant; what this adds is that the grant is a deployment setting
  and the service will have to raise it rather than assume it.
- **The translator that filters must not be poisoned by what it filters.** Two
  fixtures let an unsolicited inbound check commit a connection entry whose
  reply direction was exactly the one the outbound punch then needed; with the
  external port pinned there was no second choice, so the punch was dropped for
  as long as the peer kept retrying. Real equipment discards unsolicited inbound
  without keeping anything, and the fixtures now do too, dropping before
  translation so the entry is never confirmed. Until that landed, the matrix
  turned on which side transmitted first, which is not what any of the six cases
  is about. It is shown by making the endpoint slow again: the arrangement that
  failed three of six now passes all six.
- **One green run proved nothing here.** A first hypothesis about the difference
  was supported by a single passing run and refuted by repeating it three times
  each way. On a fixture with a race in it, a single pass is not evidence, and
  the repeat is what turned an answer that fit the facts into one that was true.
- **A candidate reported once is a candidate lost.** The reflexive address was
  returned from the call that processed the datagram carrying it and kept
  nowhere. A loop that handles one datagram at a time can read that return
  value; the shell pulls a burst per syscall and has nowhere to put it, so the
  candidate a wide-area path depends on was learned and discarded on every
  path that matters. It is retained and asked for instead.
- **Landing on a port nobody asked for is opt-in.** Exhausting the walk returns
  the bind error. A caller that would rather have any port than none asks for
  that by name and must read the bound port back, because a host that silently
  takes an arbitrary port advertises the one it wanted and receives nothing on
  it -- a peer that answers checks and never establishes.
- **Classification and timer merging are protocol decisions, so they live in the
  core rather than in the shell.** There they run on injected time and replay
  from a seed; in the shell they would be the untested glue written once per
  platform. The shell's job against an endpoint is four calls.
- A shell arming from the session alone misses every connectivity deadline; one
  arming from connectivity alone polls forever once the attempt is over, because
  a finished attempt asks for no wakeups. Both are one-line mistakes and neither
  is visible in a short test.
- **Media has nowhere to go before a path exists**, so it waits rather than being
  emitted to a default destination or dropped. Named test.
- **The event loop's upper clamp was 5 ms, which is shorter than every deadline
  the session actually arms.** It bound on every wake and reinstated exactly the
  fixed over-poll the rule beside it forbids, while the gate two lines down
  exists to prove the loop is event driven. Raised to 50 ms, where it never
  binds in normal operation and still catches a core returning nonsense.
- **The socket is opened by the shell, not by the connectivity engine.** Two
  documents said otherwise; the engine is sans-IO and owns nothing. The rule
  that mattered survives: options are set once at open and nothing lowers one
  afterwards.
- **`poll` rather than an event port, deliberately.** The loop waits on two
  descriptors, the socket and the send wake. At that count a readiness scan is
  free and an event port saves no syscall per wait, since both are one call;
  it would only add registration state and a third descriptor. The trade
  reverses if a thread ever multiplexes many guests, which the threading model
  does not do, so revisit it only if that changes.
- **Batched receive is not an optimisation.** A single outstanding receive plus
  a poll loses a keyframe burst outright, so the batch pulls up to 64 datagrams
  per syscall straight into slots the kernel writes.
- **The address length is in and out.** A reused descriptor whose length is not
  reset before each pass presents the previous datagram's value and truncates
  the source address. Reset every slot, every pass; a named test sends from two
  sockets in turn and checks the second is not reported as the first.
- **The message descriptors hold raw pointers into the batch's own
  allocations**, so one field exists purely to keep an allocation alive and is
  never read through its handle. Removing it because nothing reads it would
  leave the kernel writing through dangling pointers.
- **This crate adds no model-checking obligation, and that is a finding rather
  than a skip.** Its batches are single threaded by construction, the
  application seam is a call rather than a ring, and the one shared word is a
  teardown flag carrying no payload: a model of it passes under relaxed
  ordering too, so it could not fail. What closes the teardown race is the wake
  descriptor, which a model checker cannot represent, because it cannot execute
  a syscall. The primitives that do carry the obligation stay model checked.
- **ThreadSanitizer is the checked build here**, and it runs clean over every
  test in the crate. It covers what the model checker cannot: kernel-mediated
  concurrency across a real spawn boundary.
- A churn test over spawn and teardown cycles covers what a single pass cannot,
  and seeds the connect-and-teardown soak.
- **Teardown wakes before it joins.** Setting the state and joining strands the
  thread in its wait until the deadline expires, which turns a clean disconnect
  into a visible hang. The state is set, the loop's descriptor is notified, and
  only then is the thread joined; teardown also runs from `Drop`, so a caller
  who forgets is not the difference between a clean exit and a stranded loop.
- **The teardown test's threshold sits below the loop's wait cap, deliberately.**
  At or above it the test passes without the wake at all, because the thread
  times out into the same check and joins looking prompt. Only a threshold below
  the cap can distinguish being woken from timing out.
- **No thread raises its own priority**, and the crate says why where someone
  would otherwise add it: a library outranking its host process's interface
  thread is a priority inversion that has shipped as a hard hang. The process
  class is the lever that works and it belongs to the application.
- **The wake is taken before the application rings are pulled, never after.**
  Anything enqueued from that point on leaves the descriptor armed, so the next
  wait returns at once. The reverse order consumes the token belonging to an
  item that has not been read yet and leaves it sitting until the next timeout.
  It is the same shape as a notify that never reaches its waiter: the wake
  exists and the sequence around it loses it. Named test.
- **Producers own their own descriptor** rather than sharing a reference count,
  so the send path touches no atomic refcount and ownership stays single.
- **Wake accounting is a counter, not a description.** The loop records why each
  pass woke, so "event driven rather than polling" is a number: an idle loop
  wakes about once per deadline it armed, where a ticking one wakes an order of
  magnitude more. Asserted at the shell.
- **The kernel's segmentation rules shape the send API rather than hiding
  inside it.** Every segment but the last must be the same size and all go to
  one destination, so a burst closes on a size change, a destination change, or
  a datagram needing its own hop limit. Making that visible is what keeps the
  caller from silently producing an unsendable batch.
- **A probe never rides with anything else.** It carries a hop limit that cannot
  reach the peer, so it leaves alone and the socket is restored in the same
  call. Asserted at this layer as well as in the core, because this is the layer
  that holds the option.
- **Offload is a fast path, never a requirement**, and it is dropped for good
  the first time a kernel refuses it rather than paying a failed syscall per
  burst. The burst test asserts offload was still enabled afterwards; without
  that it would pass identically on the fallback and keep passing if offload
  silently stopped working.
- **The keepalive is the acknowledgement cadence, not a separate schedule.**
  Every acknowledgement resets the cadence, whatever prompted it, so the timer
  fires only when nothing else has sent one and an acknowledgement leaves at
  least every 30 ms for the life of a session. It carries the keepalive flag and
  a zeroed trigger when only the cadence prompted it, and the ordinary flag with
  the real trigger when data did. A working note had this recorded as "keepalive
  emission is not implemented, an idle session eventually trips liveness". That
  was wrong: the cadence already emitted, so an idle pair never died. Only the
  label and the stale trigger were wrong. An idle pair is now driven past the
  hard liveness deadline in a test rather than argued about.
- **The crypto per-thread leak cannot occur here.** The primitives in use keep no
  per-thread state, so the churn soak is kept for leaks that can still happen
  and the original cause is recorded as absent by construction rather than as
  covered. A gate that passes without testing anything is worse than no gate.

## 1: protocol core (2026-08-16)

**Fixed**

- **A group acknowledgement is not a fixed length, and requiring one dropped
  every acknowledgement a whole peer generation sends.** The count of
  cumulative entries is the number of channels the *sender* carries: this
  implementation writes nineteen, and a generation in current use writes four,
  making its acknowledgement 23 bytes rather than 83. The parser refused
  anything shorter and the shell discards a parse failure, so those
  acknowledgements vanished without a log line.

  **It presents as a peer that has stopped receiving**, which is the reading
  that costs the session: the send window only grows, every fragment goes
  stale, the scan retransmits the lot -- measured at nine times the payload --
  and the delivery deadline ends the guest as undeliverable while that peer is
  decoding perfectly well and saying so in its own latency reports. The same
  host served a different peer generation on the same build throughout, which
  is what made it read as a network fault rather than a wire one.

  The count now comes from the packet length, and a channel the sender did not
  report is treated as unreported rather than as an acknowledgement of nothing:
  reading an absent entry as a zero does nothing most of the time and, near a
  sequence wrap, looks like an acknowledgement that never happened.

- **A datagram the endpoint refuses is counted rather than only dropped.** The
  drop itself is right, but it left no trace, so a peer speaking the wire
  differently and a path carrying nothing produced identical logs -- and the
  per-channel counters cannot see it, because a rejected datagram reaches no
  channel. That is where a real mismatch hid.

- **The progress line carries datagrams and the smoothed round trip.**
  `rx_frag` counts what reached a channel, which an acknowledgement never does,
  so the line could not tell a peer that had stopped reading from one whose
  acknowledgements were arriving and being discarded. Both look like a window
  that only grows. The raw datagram counts separate them, and a round trip that
  never leaves zero says no acknowledgement was ever applied.

## 8: public C ABI (in progress)

**Changed**

- **`lowlat_host_begin_p2p` takes the port to start the bind at.** It walks from
  there exactly as the configured base does, and the port it reached still comes
  back in the credentials, so the two are an in and an out pair rather than one
  value asked and assumed. Zero asks for the configured base, which is what an
  application with no port of its own to manage passes; one that has a mapping
  on the gateway, a rule on the firewall or a pool to allocate from has it for a
  reason, and none of those survive this library choosing for it.

  **Credentials stay an output.** The reference generates them inside the SDK on
  every path -- the client's attempt, the host's approval, and the certificate
  the browser path needs -- and hands them out. An application-supplied key
  would make an integrator's random number generator the session's, and both
  directions key from that one value.

- **An exhausted port walk takes any port rather than refusing the guest.** A
  host whose range is occupied can still serve: nothing advertises the port that
  was asked for, because every candidate is built from the address the socket
  reports. Refusing turned a busy range into a guest who could not connect at
  all, which is the harsher failure and is not what a peer does.

**Fixed**

- **The readiness marker is raised after the candidates, not before.** A
  captured exchange puts every real candidate on the wire first and the marker
  last, a second after the answer: it reads as "that is all of mine, now yours"
  rather than "I am ready, begin". It had been moved ahead of them on reasoning
  about unblocking the peer sooner, which the capture does not support.

## 2: connectivity (2026-08-16)

**Fixed**

- **Both address families reach the wire.** Four faults, found by reading the
  candidate exchange end to end against a multi-peer capture.

  **A peer's candidate was edited as text before it was parsed.** The v4-mapped
  prefix was stripped from the front of the string, which handles the dotted
  spelling a peer usually sends and turns the equally valid hex spelling into a
  fragment that parses as nothing -- so that candidate was dropped without a
  word and the peer was never probed there. It is parsed first now, and the
  collapse to IPv4 is left to the connectivity engine, which already does it to
  every address it is handed; a second copy here would be a second place for
  that rule to drift.

  **No IPv6 host candidate was offered at all.** The routing-table probe asked
  the v4 family only, so a machine with global v6 advertised its v4 address and
  nothing else, and a v6-only peer had nothing from us to probe. Both families
  are asked now, and a family the machine does not have contributes nothing
  rather than failing. Verified live: the service that offered one address now
  offers two.

  **A reflexive server name contributed one family, whichever the resolver put
  first.** A dual-stack name answers with both and the order follows the host's
  own addressing, so a machine with global v6 learned its v6 reflexive address
  and no v4 one. One of each family is taken, and because two per name can
  exceed what the engine holds, what is dropped is now logged rather than
  silently discarded.

  **A readiness marker was parsed before its flag was read.** The receiver
  ignores the address on one, so peers put different things there -- the capture
  carries both the well-known placeholder and a sender's own reflexive address
  -- and an unparseable one took the barrier with it. A peer that withholds its
  real candidates until the barrier arrives then waits for something that had
  already come, with nothing logged at either end. The flag is read first.

- **The v6 path refuses to fragment.** `IP_MTU_DISCOVER` was set and
  `IPV6_MTU_DISCOVER` was not, and neither setting carries to the other:
  measured, a dual-stack socket sat at the v6 default, which fragments locally
  rather than refusing. The path probe reads an arrival as the size having
  worked, and since IPv6's minimum is 1280 while the ladder climbs to 1400, the
  rungs above the minimum were reportable on a path that could only carry them
  in pieces.

- **Host candidates are gathered by the SDK, not by the application.** Which
  local addresses are worth offering is a connectivity decision with a rule
  behind it, and an application that had to re-derive that rule would reach a
  different answer per integration -- the daemon had the whole filter in its
  own `main`, where nothing else could reach it. It lives beside the socket
  now, and the seam raises a host candidate as an ordinary candidate event, so
  an application relays what it is given and decides nothing. **The readiness
  marker is raised before them**, since a peer may withhold its own candidates
  until it has seen one and anything queued ahead of it delays both directions.

  Reading a peer's candidate exchange moved the other way, into the signaling
  crate that already owns the message: the barrier and the address parse are
  what that message means, not what a host does with it. The daemon's `main` is
  wiring again and carries no tests, because it carries nothing to test.

- **IPv4 host candidates are enumerated, not probed.** This machine sits on one
  subnet through both a wired and a wireless interface, and the routing-table
  probe named only the wired one -- a peer that could reach the other was
  offered nothing it could use. Every interface that is up is walked now, and
  only private address space is kept: a publicly routable address is already
  discoverable reflexively, so offering it as a host candidate too is a
  duplicate that costs part of a bounded check budget.

  **The v6 side stays probed, which is the opposite treatment for the same
  reason.** There is no translation on that family, so the address a peer sees
  is the source we would send from, and one interface here carries three global
  addresses at once -- a stable one, a temporary one and a route-local one -- of
  which only the kernel's chosen source is worth advertising. Enumerating offers
  all three and makes the peer spend checks finding out which answers.

  Shared address space is offered behind `--shared-address-space`, reachable
  only when both ends are behind the same carrier translation or on the same
  overlay network. The list is capped and a cap that binds is logged.

- **Reflexive servers are named, and both families of a name are asked.** A
  literal can only ever be one family, and a v4 literal is why this host had no
  v6 reflexive candidate to offer: a dual-stack name answers with an A and an
  AAAA record and both are now taken, one per family, with what will not fit
  reported rather than dropped in silence. A name that does not resolve is
  reported and skipped by the service, because an attempt with no reflexive
  server still punches on what it gathered locally; the configuration call
  refuses instead, while the caller can still fix it. The rule lives in one
  place and both front doors call it.

  **A host-side switch for refusing IPv6 was built and then removed.** Which
  families a session uses is the connecting side's to decide, and a stock peer
  with IPv6 turned off already stops offering v6 addresses on its own -- so the
  switch duplicated a decision that was already being made, in the wrong place.

- **A candidate that is not an address is declined out loud.** Peers anonymise
  host candidates behind a `.local` name that only multicast resolution
  answers. None is resolved, which is correct, but a candidate silently dropped
  and one deliberately declined are indistinguishable afterwards.



The punch, sans-IO like the rest of the core. Candidates in, checks out, a path
or a typed failure.

**Added**

- `stun`: the check codec. Binding requests carrying the attribute set and order
  a peer expects, binding responses carrying the address a request was observed
  from, integrity and fingerprint over both.
- `conn`: the punch state machine. Candidate table, check schedule, the
  once-per-attempt mapping probe, first-answer-wins path selection, and a typed
  failure when the window closes.
- An output carries a destination and a send-time TTL, so a probe cannot be
  emitted without the shell being told to restore the socket afterwards.
- `hmac` and `sha1`, default features off, asserted allocation free rather than
  assumed to be.
- `demux`: the two-byte classification that lets checks and media share one
  socket.
- Reflexive discovery: bare binding requests to a server, and the address it
  reports emitted as a candidate.
- `check` fuzz target over the classifier, the parser, every accessor, and
  verification.
- `lowlat-sim`: address translation modelled as two independent behaviours,
  chained translators, hairpin, a seeded path with loss, duplication,
  reordering, jitter, and hop-limited delivery.
- The topology matrix, each case stating the outcome it expects.
- The recovery gate: ten thousand messages across a degraded path, delivered
  and in order.
- Network namespace fixtures: six topologies against a real kernel, driven by a
  fixture endpoint that runs the engine over a real socket.
- Peer-reflexive candidates: the source address of a verified check becomes a
  candidate and is checked like any other.

**Notes**

- **The check length field is written twice.** Integrity covers a message whose
  length claims to end after the integrity attribute, while the length left on
  the wire claims to end after the fingerprint. Hashing the bytes as received
  fails every message. The digest is fed a substituted value instead of the
  message being copied and edited.
- **Integrity and fingerprint must be adjacent and last**, and a message outside
  52 to 256 bytes is refused before parsing. A peer rejects both cases with no
  diagnostic, so the codec rejects at exactly the same boundaries.
- **The mapping probe is emitted once per attempt, not once per candidate.** It
  exists to open the local mapping, not to reach anyone, so repeating it per
  candidate buys nothing and spends budget.
- **There are two passwords and swapping them still authenticates.** A check we
  send is signed with the peer's password; a check we receive was signed with
  ours. Both directions carry a test that fails if they are exchanged.
- **The window is 7500 ms at a 500 ms per-candidate cadence**, so an attempt has
  about fifteen checks per candidate and no slow retry tier behind it. A
  candidate that cannot answer must therefore never be admitted, which is why a
  gateway mapping outside globally routable space is discarded rather than
  offered.
- Transaction identifiers are derived from a per-session seed rather than
  generated. The identifier is echoed rather than validated and integrity is
  what authenticates, so deriving it keeps the core free of a random number
  generator and makes a failing run replayable from its seed alone.

- **Two trust domains share the check codec.** A peer check is authenticated and
  verification is the whole of its admission. A reflexive server's answer
  carries no credentials at all, so it is admitted only on a transaction
  identifier still outstanding toward that exact address. Parsing therefore
  accepts an unauthenticated message and can never be mistaken for having
  authenticated one, which is why `is_authenticated` exists and why
  verification refuses such a message under every password.
- **Classification is asymmetric on purpose.** Anything not shaped like a check
  goes to the record layer, where authentication rejects it, so the check
  parser is never handed input that was not already check-shaped.
- **Mapping and filtering are separate knobs**, and the matrix is the pairings
  of them. Mapping decides whether the address a peer was told about is the one
  our packets leave from, which is what a punch depends on; filtering decides
  what is let back in, which is what simultaneous open defeats. A model with one
  knob cannot express the difference and the difference is the whole matrix.
- **Carrier-grade translation is decided by mapping behaviour, not by the number
  of layers.** Two layers that keep mappings endpoint independent are punchable
  and the matrix requires them to establish; a symmetric carrier translator is
  not. The plan previously assumed all carrier-grade cases fail, which would
  have made a real regression on that path look like expected behaviour.
- **Half the matrix is expected to fail**, so every case states its expected
  outcome and the timeout cases require the specific failure rather than any
  failure. Two pairs differ by a single behaviour flag and produce opposite
  outcomes, which is what shows the harness can report both.

- **Recovery figures**, ten thousand messages on one channel: a clean path
  delivers them in 440 ms of simulated time; five percent loss with five percent
  reordering takes 4530 ms and discards 1323 datagrams; twenty percent loss with
  ten percent reordering and five percent duplication takes 24705 ms and
  discards 8644, and still converges with nothing lost or reordered at the
  application. The order-of-magnitude cost at five percent is the in-order
  channel stalling behind each gap until the retransmission arrives, which is
  the expected shape and is worth remembering when reading a freeze.
- A clean run is compared against a lossy one in the same test, because a
  recovery suite where the conditions silently failed to apply would otherwise
  pass while measuring nothing.

- **A default masquerade rule is not a cone translator.** It reallocates the
  source port per destination, which is address-and-port-dependent mapping, so
  the stock configuration is symmetric. A fixture built on it looks like a
  port-restricted cone, fails to punch, and confirms the exact opposite of what
  it was written to check. Every cone topology pins the external port; only the
  symmetric case is left at the default.
- **The path between fixture endpoints must be longer than a mapping probe can
  travel.** On a short path the probe crosses the whole fabric and reaches the
  far translator before that side has sent anything, which creates an entry in
  the inbound direction; the far side's own outbound then matches that entry as
  a reply, so no inward path is ever established and both sides time out. This
  is the mechanism the reduced TTL exists to avoid, and it is only visible with
  real distance. Carrier-grade needs one hop more than a plain gateway, because
  the probe must die before reaching either of that side's two translators.
- **An endpoint that exits the moment it establishes strands the other side.**
  Answering checks is unconditional and outlives path selection, so the fixture
  keeps running for a settling period after a path is found. Without it one side
  established and the other timed out, on every topology.

- **Peer-reflexive candidates are not optional, and a wide-area run is what
  found that.** Under symmetric translation the address a peer advertised was
  created toward a reflexive server, so its packets to us leave from a different
  mapping and the advertised address is unreachable. Only the address its check
  actually arrived from is. Without this the far side answers our checks while
  never finding a path of its own, and a host that never finds a path never
  sends media. The failure is one-sided and looks like the peer connecting
  successfully.
- Neither the simulator nor the namespace fixtures caught it, because in every
  case there both sides advertised addresses that were genuinely reachable. The
  matrix now carries the symmetric-to-full-cone pairing that exposes it; it
  failed before the change with exactly the wide-area symptom.
- Admission is the check having authenticated, and nothing weaker. An
  unauthenticated source address would let anyone able to reach the socket
  decide where we send.

**Gate closed 2026-08-16.**

```
matrix:   10 topologies simulated, 6 against a real kernel, 0 unexpected
wide area: both sides established between two networks, 32 ms to first path
recovery: 10000 messages at 5 percent loss and reorder, in order, 4530 ms
fuzz:     check parser 35.3M executions, no crash
tests:    206 passed; clippy, fmt, ascii clean
```

The wide-area run is the item that earned its place: both synthetic tiers were
green while a one-sided failure sat in the engine, because in every synthetic
case both sides advertised addresses that were genuinely reachable.

## 1: protocol core (2026-08-16)

Sans-IO, `no_std`, allocation free. Bytes in, bytes out, time as a parameter.

**Added**

- `envelope`: the record layer, both ciphers, nonce derived from the credential.
- `packet`: data packets and group acknowledgements with the full flag validation matrix.
- `message`: the length-prefix framing and fragmentation arithmetic.
- `channel`: the receive ring, length-driven reassembly, and the stall escape.
- `send`: the send ring, retransmission timeout, fast retransmission, staleness scan.
- `congestion`: the host-local rate controller.
- `pmtu`: path probing.
- `control`, `video`: message headers and keyframe classification.
- `session`: the facade the shell drives.
- Fuzz targets for every surface that parses network bytes.

**Notes**

- **The nonce is not a zero prefix plus a counter.** The credential decodes to the key
  followed by a four-byte nonce prefix, which is why a recorded key is 72 hex characters
  rather than 64. Found by reading a working implementation before running the corpus, not by
  the corpus failing.
- **The cipher is a parameter, never inferred from material length.** The legacy path keys
  from a 32-byte fingerprint with a 16-byte key, so a length guess picks the wrong cipher and
  fails every packet on the one path with no corpus to catch it.
- **Reassembly is length-driven and ignores the last-fragment flag.** Keying on the flag works
  against a well-behaved sender and fails exactly when a tail is truncated or reordered.
- **The retransmission timeout is not the congestion level table.** It is per fragment and
  exponential in the retry count; the table classifies staleness, and the scan produces the
  count the controller consumes.
- **The stall escape jumps to the furthest resumable slot, never the nearest.** Jumping to the
  nearest crawls the window one gap at a time. Which slots are resumable is the caller's
  decision, because only the layer that understands the payload can tell a message start from
  the middle of one.
- **The first round-trip sample seeds the estimate outright.** Averaging against zero would
  leave it an order of magnitude low for the first dozen samples, and the retransmission
  timeout is built on it.
- **The core contains no `unsafe`.** Every path uses checked slicing. That was not a goal; it
  is what fell out of writing the parsers against hostile input, and it moves the `miri`
  obligation to `lowlat-common` where the risk actually is.

## 0: workspace and common primitives (2026-08-15)

**Added**

- Cargo workspace, edition 2024, eleven crates with the dependency direction enforced by the
  manifest. Directories are unprefixed; package names carry `lowlat-`. The shared library
  target is named `lowlat`, so it links as `liblowlat`.
- `lowlat-common`:
  - `clock`: monotonic time, **fractional-millisecond** intervals, absolute-deadline sleep
    built from `CLOCK_MONOTONIC` with a 200 us spin finish.
  - `wait`: address-based wait and wake over the raw futex on Linux, with a bucketed portable
    fallback. Wait and notify live in one module because they are one primitive.
  - `spsc`: bounded single-producer single-consumer ring, fixed capacity, no allocation after
    construction, never blocks, never grows.
  - `seq`: RFC 1982 serial comparisons.
  - `bytes`: bounds-checked fixed-width wire accessors, all returning options.
  - `log`: leveled logging with an application sink; trace compiled out in release.
  - `alloc_counter`: thread-local counting allocator behind a test-only feature.
- Deterministic swap of atomics and cells for model checking, so one body of ring code serves
  both the real build and `loom`.
- CI: ASCII check, format, clippy with warnings denied, tests, release build, model checking,
  dependency and license audit, sanitizers.
- `deny.toml`. The GPL denial is load bearing: codec libraries are loaded at runtime and never
  linked, and this is what makes a violation a build failure rather than a discipline.
- Pre-commit hook running the ASCII check on staged files.

**Notes**

- **The model check was shown capable of failing.** Weakening the producer's release store to
  relaxed makes `loom` report a causality violation. A passing check that has never failed is
  not yet evidence.
- **The ASCII checker was found silently passing.** It reported success while examining zero
  files, because a directory argument fell through its file filter. Fixed to expand
  directories, and the incident is cited in [08-testing.md](08-testing.md) 8 as the concrete
  case for the harness rule.
- Hardware encode confirmed working in the development VM by `scripts/probe-capture.sh`
  stage 3: 1080p60, 60 frames. That is what Phase 5 depends on, and it is now measured rather
  than inferred.
- Gate 3's wording was corrected from "strictly monotonic" to non-decreasing-and-advancing.
  The platform guarantees the former, not the latter, and asserting strict increase would test
  the timer's resolution rather than our contract.
