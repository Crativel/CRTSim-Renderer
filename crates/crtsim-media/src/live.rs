//! Live pictures from this computer: its cameras, its screens and its windows, captured by
//! FFmpeg and read as they come. Only the newest frame is kept, so a renderer that falls behind
//! skips frames instead of showing them late.
//!
//! Which capture FFmpeg offers depends on the system: Video4Linux and X11 on Linux, DirectShow
//! and GDI on Windows, and AVFoundation on macOS. It sees no Wayland windows, so a Wayland
//! desktop is asked to share its screen or a window itself, as a browser or OBS asks it.
use crate::{process::Process, tools::Tool};
use anyhow::{ensure, Context, Result};
use image::RgbaImage;
use std::{
    ffi::OsString,
    io::{BufRead, BufReader},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::JoinHandle,
};

#[cfg(target_os = "linux")]
mod pipewire;
#[cfg(target_os = "linux")]
mod portal;

/// What opening a live input says when its desktop asked what to share and was told nothing.
pub const NOT_CHOSEN: &str = "No screen or window was chosen";

/// The longest side a capture is read at. The CRT's signal is far smaller, and a 4K screen's
/// every frame through a pipe is a gigabyte and more a second.
const LONGEST: u32 = 1920;

/// What a live input captures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Camera,
    Screen,
    Window,
    /// A screen or window that the desktop asks for in a dialog of its own when it is opened.
    Shared,
}

/// Something on this computer that can be watched live.
#[derive(Clone, Debug)]
pub struct LiveInput {
    /// What the system calls it.
    pub name: String,
    pub kind: InputKind,
    opens: Opens,
}

/// How a live input is opened.
#[derive(Clone, Debug)]
enum Opens {
    /// By FFmpeg, with these arguments.
    Ffmpeg(Vec<OsString>),
    #[cfg(target_os = "linux")]
    Portal(portal::Leave),
}

impl LiveInput {
    fn new(kind: InputKind, name: impl Into<String>, arguments: &[&str]) -> Self {
        Self {
            name: name.into(),
            kind,
            opens: Opens::Ffmpeg(arguments.iter().map(OsString::from).collect()),
        }
    }

    /// Whether FFmpeg captures it, rather than the desktop.
    pub fn needs_ffmpeg(&self) -> bool {
        matches!(self.opens, Opens::Ffmpeg(_))
    }

    #[cfg(test)]
    fn device(&self) -> Option<&str> {
        match &self.opens {
            Opens::Ffmpeg(arguments) => arguments.last()?.to_str(),
            #[cfg(target_os = "linux")]
            Opens::Portal(_) => None,
        }
    }
}

/// Everything that can be watched now, cameras first. Windows come and go, so a menu asks
/// each time it opens. FFmpeg is run to list cameras where only it knows them.
pub fn live_inputs() -> Vec<LiveInput> {
    #[cfg(target_os = "linux")]
    return [
        linux_cameras(),
        portal::shared(),
        x11::screens_and_windows(),
    ]
    .concat();
    #[cfg(windows)]
    return [
        listed("dshow", "dummy", dshow_cameras),
        vec![LiveInput::new(
            InputKind::Screen,
            "Whole desktop",
            &[
                "-f",
                "gdigrab",
                "-framerate",
                "60",
                "-draw_mouse",
                "0",
                "-i",
                "desktop",
            ],
        )],
        windows_titles(),
    ]
    .concat();
    #[cfg(target_os = "macos")]
    return listed("avfoundation", "", avfoundation_devices);
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    vec![]
}

/// The devices FFmpeg's `format` lists, read from what it prints by `parse`.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn listed(format: &str, input: &str, parse: fn(&str) -> Vec<LiveInput>) -> Vec<LiveInput> {
    let mut command = std::process::Command::new(Tool::Ffmpeg.executable());
    command.args(["-hide_banner", "-nostdin", "-f", format]);
    command.args(["-list_devices", "true", "-i", input]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    // It lists them on its error output and then fails, having opened nothing.
    let printed = command
        .stdin(std::process::Stdio::null())
        .output()
        .map(|output| output.stderr)
        .unwrap_or_default();
    parse(&String::from_utf8_lossy(&printed))
}

/// The cameras in DirectShow's list: lines such as `[dshow @ 0x…] "USB Camera" (video)`, or in
/// older FFmpegs names under a heading for video devices.
#[cfg_attr(not(windows), allow(dead_code))]
fn dshow_cameras(printed: &str) -> Vec<LiveInput> {
    let mut video = false;
    let mut cameras = vec![];
    for line in printed.lines() {
        if line.contains("DirectShow video devices") {
            video = true;
        } else if line.contains("DirectShow audio devices") {
            video = false;
        }
        let Some((_, rest)) = line.split_once('"') else {
            continue;
        };
        let Some((name, after)) = rest.rsplit_once('"') else {
            continue;
        };
        let camera = after.contains("(video)") || (video && !after.contains('('));
        if camera && !name.starts_with('@') && !line.contains("Alternative name") {
            let device = format!("video={name}");
            cameras.push(LiveInput::new(
                InputKind::Camera,
                name,
                &["-f", "dshow", "-rtbufsize", "64M", "-i", &device],
            ));
        }
    }
    cameras
}

/// The cameras and screens in AVFoundation's list: lines such as
/// `[AVFoundation indev @ 0x…] [0] FaceTime HD Camera` under its heading for video devices.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn avfoundation_devices(printed: &str) -> Vec<LiveInput> {
    let mut video = false;
    let mut devices = vec![];
    for line in printed.lines() {
        if line.contains("video devices:") {
            video = true;
            continue;
        }
        if line.contains("audio devices:") {
            video = false;
        }
        let Some((number, name)) = line
            .split_once("] [")
            .and_then(|(_, rest)| rest.split_once("] "))
        else {
            continue;
        };
        if !video || number.parse::<u32>().is_err() {
            continue;
        }
        let screen = name.starts_with("Capture screen");
        let device = format!("{number}:none");
        devices.push(if screen {
            LiveInput::new(
                InputKind::Screen,
                name.replace("Capture screen", "Screen"),
                &["-f", "avfoundation", "-framerate", "60", "-i", &device],
            )
        } else {
            LiveInput::new(
                InputKind::Camera,
                name,
                &["-f", "avfoundation", "-framerate", "30", "-i", &device],
            )
        });
    }
    devices.sort_by_key(|device| device.kind == InputKind::Screen);
    devices
}

/// The cameras Video4Linux knows, named as their drivers name them. A camera has a node or two
/// more that give no picture, which its first stands in for.
#[cfg(target_os = "linux")]
fn linux_cameras() -> Vec<LiveInput> {
    let Ok(nodes) = std::fs::read_dir("/sys/class/video4linux") else {
        return vec![];
    };
    let mut cameras: Vec<(u32, LiveInput)> = nodes
        .filter_map(|node| {
            let node = node.ok()?;
            let file = node.file_name().into_string().ok()?;
            let number = file.strip_prefix("video")?.parse().ok()?;
            let first = std::fs::read_to_string(node.path().join("index"))
                .map_or(true, |index| index.trim() == "0");
            let name = std::fs::read_to_string(node.path().join("name"))
                .map_or_else(|_| file.clone(), |name| name.trim().to_owned());
            let device = format!("/dev/{file}");
            first.then(|| {
                let arguments = ["-f", "v4l2", "-i", device.as_str()];
                (number, LiveInput::new(InputKind::Camera, name, &arguments))
            })
        })
        .collect();
    cameras.sort_by_key(|(number, _)| *number);
    cameras.into_iter().map(|(_, camera)| camera).collect()
}

/// The screen and the windows of an X11 desktop.
#[cfg(target_os = "linux")]
mod x11 {
    use super::{InputKind, LiveInput};
    use x11rb::{
        connection::Connection as _,
        protocol::xproto::{AtomEnum, ConnectionExt as _, Window},
        rust_connection::RustConnection,
    };

    pub fn screens_and_windows() -> Vec<LiveInput> {
        // Under Wayland, X11's screen is black and its windows are only some of those there are.
        let x11 = !super::portal::session();
        let Some(display) = std::env::var("DISPLAY").ok().filter(|_| x11) else {
            return vec![];
        };
        let grab = |kind, name: &str, more: &[&str]| {
            let start = ["-f", "x11grab", "-framerate", "60", "-draw_mouse", "0"];
            LiveInput::new(kind, name, &[&start[..], more, &["-i", &display]].concat())
        };
        let mut inputs = vec![grab(InputKind::Screen, "Whole desktop", &[])];
        let own = std::process::id();
        for (id, title) in windows(own).unwrap_or_default() {
            let id = id.to_string();
            inputs.push(grab(InputKind::Window, &title, &["-window_id", &id]));
        }
        inputs
    }

    /// The windows the window manager lists, with their titles, but for this program's `own`.
    fn windows(own: u32) -> Option<Vec<(Window, String)>> {
        let (connection, screen) = RustConnection::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        let atom = |name: &str| -> Option<u32> {
            let asked = connection.intern_atom(false, name.as_bytes()).ok()?;
            Some(asked.reply().ok()?.atom)
        };
        let property = |window, property, kind: u32, longs| {
            let asked = connection
                .get_property(false, window, property, kind, 0, longs)
                .ok()?;
            asked.reply().ok()
        };
        let any = u32::from(AtomEnum::ANY);
        let (list, title, process) = (
            atom("_NET_CLIENT_LIST")?,
            atom("_NET_WM_NAME")?,
            atom("_NET_WM_PID")?,
        );
        let clients = property(root, list, any, 1024)?;
        let found = clients
            .value32()?
            .filter_map(|window| {
                let owner = property(window, process, any, 1);
                if owner.and_then(|owner| owner.value32()?.next()) == Some(own) {
                    return None;
                }
                let named = property(window, title, any, 256)
                    .filter(|named| !named.value.is_empty())
                    .or_else(|| property(window, AtomEnum::WM_NAME.into(), any, 256))?;
                let title = String::from_utf8_lossy(&named.value).trim().to_owned();
                (!title.is_empty()).then_some((window, title))
            })
            .collect();
        Some(found)
    }
}

/// The titles of the windows on screen, which GDI's capture opens them by.
#[cfg(windows)]
fn windows_titles() -> Vec<LiveInput> {
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM},
        System::Threading::GetCurrentProcessId,
        UI::WindowsAndMessaging::{
            EnumWindows, GetWindowLongW, GetWindowTextW, GetWindowThreadProcessId, IsIconic,
            IsWindowVisible, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
        },
    };

    unsafe extern "system" fn found(window: HWND, titles: LPARAM) -> i32 {
        // Safety: `titles` is the vector given to `EnumWindows` below, which outlives it, and
        // `window` is a window the system has just named.
        unsafe {
            let titles = &mut *(titles as *mut Vec<String>);
            let mut owner = 0;
            GetWindowThreadProcessId(window, &mut owner);
            let tool = GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0;
            if owner == GetCurrentProcessId()
                || tool
                || IsWindowVisible(window) == 0
                || IsIconic(window) != 0
            {
                return 1;
            }
            let mut buffer = [0u16; 512];
            let length = GetWindowTextW(window, buffer.as_mut_ptr(), buffer.len() as i32);
            let title = String::from_utf16_lossy(&buffer[..length.max(0) as usize]);
            if !title.trim().is_empty() && !titles.contains(&title) {
                titles.push(title);
            }
        }
        1
    }

    let mut titles: Vec<String> = vec![];
    // Safety: the vector outlives the call, which runs `found` before it returns.
    unsafe {
        EnumWindows(Some(found), std::ptr::addr_of_mut!(titles) as LPARAM);
    }
    titles
        .into_iter()
        .map(|title| {
            let device = format!("title={title}");
            LiveInput::new(
                InputKind::Window,
                title,
                &[
                    "-f",
                    "gdigrab",
                    "-framerate",
                    "60",
                    "-draw_mouse",
                    "0",
                    "-i",
                    &device,
                ],
            )
        })
        .collect()
}

/// A live input open. Dropping it stops the capture.
pub struct Live(Capture);

enum Capture {
    Ffmpeg(Piped),
    #[cfg(target_os = "linux")]
    Portal(portal::Shared, Newest),
}

impl Live {
    /// Starts capturing `input`, until `cancel` or a drop. One the desktop shares is asked for
    /// first, which takes as long as the person does.
    pub fn open(input: &LiveInput, cancel: &Arc<AtomicBool>) -> Result<Self> {
        Ok(Self(match &input.opens {
            Opens::Ffmpeg(arguments) => Capture::Ffmpeg(Piped::open(arguments, cancel)?),
            #[cfg(target_os = "linux")]
            Opens::Portal(leave) => {
                let newest = Newest::default();
                Capture::Portal(portal::Shared::open(leave, &newest, cancel)?, newest)
            }
        }))
    }

    /// The newest frame, if one has come since the last was taken. An error once the capture
    /// has ended, as when its window has closed.
    pub fn newest(&mut self) -> Result<Option<RgbaImage>> {
        match &mut self.0 {
            Capture::Ffmpeg(piped) => piped.newest(),
            #[cfg(target_os = "linux")]
            Capture::Portal(shared, newest) => {
                if let Some(raw) = newest.take() {
                    let picture = raw.picture(LONGEST);
                    let picture = picture.context("The shared picture has no size")?;
                    crtsim_core::config::validate_size(picture.dimensions())?;
                    return Ok(Some(picture));
                }
                shared.check()?;
                Ok(None)
            }
        }
    }
}

/// The newest frame a desktop has shared, until it is taken.
#[cfg(target_os = "linux")]
#[derive(Clone, Default)]
struct Newest(Arc<Mutex<Option<pipewire::Raw>>>);

#[cfg(target_os = "linux")]
impl Newest {
    fn put(&self, raw: pipewire::Raw) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(raw);
    }

    fn take(&self) -> Option<pipewire::Raw> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

/// A capture FFmpeg makes, read from its pipe.
struct Piped {
    process: Process,
    newest: Arc<Mutex<Option<RgbaImage>>>,
    ended: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

impl Piped {
    fn open(arguments: &[OsString], cancel: &Arc<AtomicBool>) -> Result<Self> {
        let mut command = Tool::Ffmpeg.command();
        // Nothing is held back to look ahead in: a frame is of use only now.
        command.args(["-fflags", "nobuffer", "-flags", "low_delay"]);
        command.args(arguments);
        let scale = format!(
            "scale=w='if(gte(iw,ih),min(iw,{LONGEST}),-2)':h='if(gte(iw,ih),-2,min(ih,{LONGEST}))'"
        );
        // Each frame is a PPM, whose header says its size, which FFmpeg alone knows.
        command.args(["-an", "-vf", &scale, "-fps_mode", "passthrough"]);
        command.args(["-c:v", "ppm", "-f", "image2pipe", "pipe:1"]);
        Self::start(Process::spawn(&mut command, cancel)?)
    }

    fn start(mut process: Process) -> Result<Self> {
        drop(process.stdin());
        let mut stream = BufReader::with_capacity(1 << 20, process.stdout());
        let newest = Arc::new(Mutex::new(None));
        let ended = Arc::new(AtomicBool::new(false));
        let (keep, end) = (newest.clone(), ended.clone());
        let reader = std::thread::spawn(move || {
            // A stream cut short is the capture ending, which its process explains.
            while let Ok(Some(frame)) = read_ppm(&mut stream) {
                *keep.lock().unwrap() = Some(frame);
            }
            end.store(true, Ordering::Relaxed);
        });
        Ok(Self {
            process,
            newest,
            ended,
            reader: Some(reader),
        })
    }

    fn newest(&mut self) -> Result<Option<RgbaImage>> {
        if let Some(frame) = self.newest.lock().unwrap().take() {
            return Ok(Some(frame));
        }
        if self.ended.load(Ordering::Relaxed) {
            self.process.wait()?;
            anyhow::bail!("The live input has ended");
        }
        Ok(None)
    }
}

impl Drop for Piped {
    fn drop(&mut self) {
        self.process.kill();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// The next picture of a stream of PPMs, or none at its end.
fn read_ppm(stream: &mut impl BufRead) -> Result<Option<RgbaImage>> {
    let mut number = |first: bool| -> Result<Option<u32>> {
        let mut digits = String::new();
        loop {
            let mut byte = [0];
            if stream.read(&mut byte)? == 0 {
                ensure!(first && digits.is_empty(), "The picture is cut short");
                return Ok(None);
            }
            match byte[0] {
                space if space.is_ascii_whitespace() => {
                    if !digits.is_empty() {
                        return Ok(Some(digits.parse()?));
                    }
                }
                // The kind of file, `P6`, reads as the number 6.
                b'P' if first && digits.is_empty() => {}
                digit if digit.is_ascii_digit() && digits.len() < 9 => digits.push(digit.into()),
                _ => anyhow::bail!("Not a PPM picture"),
            }
        }
    };
    let Some(kind) = number(true)? else {
        return Ok(None);
    };
    let mut next = || number(false)?.context("The picture is cut short");
    let (width, height, most) = (next()?, next()?, next()?);
    ensure!(kind == 6 && most == 255, "Not an 8-bit colour PPM picture");
    crtsim_core::config::validate_size((width, height))?;
    let mut rgb = vec![0; width as usize * height as usize * 3];
    stream.read_exact(&mut rgb)?;
    let rgba = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2], 255])
        .collect();
    Ok(RgbaImage::from_raw(width, height, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_read_one_after_another_with_their_own_sizes() {
        let mut stream = b"P6\n2 1\n255\n".to_vec();
        stream.extend([1, 2, 3, 10, 13, 32]);
        stream.extend(b"P6\n1 1\n255\n");
        stream.extend([7, 8, 9]);
        let mut stream = stream.as_slice();
        let first = read_ppm(&mut stream).unwrap().unwrap();
        assert_eq!(first.dimensions(), (2, 1));
        assert_eq!(first.as_raw(), &[1, 2, 3, 255, 10, 13, 32, 255]);
        let second = read_ppm(&mut stream).unwrap().unwrap();
        assert_eq!(second.as_raw(), &[7, 8, 9, 255]);
        assert!(read_ppm(&mut stream).unwrap().is_none());
        assert!(read_ppm(&mut b"P6\n2 2\n255\nab".as_slice()).is_err());
        assert!(read_ppm(&mut b"GIF89a".as_slice()).is_err());
    }

    #[test]
    fn cameras_are_read_from_what_ffmpeg_lists_on_windows() {
        let newer = "[dshow @ 01] \"USB Camera\" (video)\n\
                     [dshow @ 01]   Alternative name \"@device_pnp_\\\\?\\usb#vid\"\n\
                     [dshow @ 01] \"Microphone (USB)\" (audio)\n";
        let older = "[dshow @ 01] DirectShow video devices (some may be both)\n\
                     [dshow @ 01]  \"USB Camera\"\n\
                     [dshow @ 01]     Alternative name \"@device_pnp_\\\\?\\usb#vid\"\n\
                     [dshow @ 01] DirectShow audio devices\n\
                     [dshow @ 01]  \"Microphone\"\n";
        for printed in [newer, older] {
            let cameras = dshow_cameras(printed);
            assert_eq!(cameras.len(), 1, "{cameras:?}");
            assert_eq!(cameras[0].name, "USB Camera");
            assert_eq!(cameras[0].device(), Some("video=USB Camera"));
        }
    }

    #[test]
    fn cameras_and_screens_are_read_from_what_ffmpeg_lists_on_a_mac() {
        let printed = "[AVFoundation indev @ 0x1] AVFoundation video devices:\n\
                       [AVFoundation indev @ 0x1] [0] Capture screen 0\n\
                       [AVFoundation indev @ 0x1] [1] FaceTime HD Camera\n\
                       [AVFoundation indev @ 0x1] AVFoundation audio devices:\n\
                       [AVFoundation indev @ 0x1] [0] MacBook Pro Microphone\n";
        let devices = avfoundation_devices(printed);
        let named: Vec<_> = devices.iter().map(|d| (d.kind, d.name.as_str())).collect();
        assert_eq!(
            named,
            [
                (InputKind::Camera, "FaceTime HD Camera"),
                (InputKind::Screen, "Screen 0")
            ]
        );
        assert_eq!(devices[0].device(), Some("1:none"));
    }

    /// FFmpeg's test pattern stands in for a device.
    #[test]
    #[ignore = "needs FFmpeg"]
    fn the_newest_frame_is_the_one_given_and_the_end_is_told() {
        let input = LiveInput::new(
            InputKind::Camera,
            "Test pattern",
            &[
                "-re",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=2400x1200:rate=30:duration=1",
            ],
        );
        let cancel = Arc::new(AtomicBool::new(false));
        let mut live = Live::open(&input, &cancel).unwrap();
        let started = std::time::Instant::now();
        let mut frames = 0;
        let end = loop {
            match live.newest() {
                Ok(Some(frame)) => {
                    assert_eq!(
                        frame.dimensions(),
                        (1920, 960),
                        "no larger than it is of use"
                    );
                    frames += 1;
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(5)),
                Err(e) => break e.to_string(),
            }
            assert!(started.elapsed().as_secs() < 30, "the end never came");
        };
        assert!(frames > 3, "{frames}");
        assert_eq!(end, "The live input has ended");
    }

    /// Whatever the desktop gives when it is asked: run it where the portal asks nobody, or
    /// choose something in its dialog.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a Wayland session with a screen-sharing portal"]
    fn a_wayland_desktop_shares_its_screen() {
        let inputs = live_inputs();
        let shared = inputs.iter().find(|input| input.kind == InputKind::Shared);
        let shared = shared.expect("this desktop shares nothing");
        assert!(!shared.needs_ffmpeg());
        let cancel = Arc::new(AtomicBool::new(false));
        for again in [false, true] {
            let mut live = Live::open(shared, &cancel).unwrap();
            let started = std::time::Instant::now();
            let frame = loop {
                if let Some(frame) = live.newest().unwrap() {
                    break frame;
                }
                assert!(started.elapsed().as_secs() < 20, "no frame came");
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            assert!(frame.width().max(frame.height()) <= LONGEST);
            if let Some(folder) = std::env::var_os("CRTSIM_TEST_OUTPUT") {
                let file = format!("shared-{again}.png");
                frame
                    .save(std::path::Path::new(&folder).join(file))
                    .unwrap();
            }
        }
    }
}
