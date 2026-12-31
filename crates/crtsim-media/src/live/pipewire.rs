//! Frames from a PipeWire stream, as a Wayland desktop shares its screens and windows. PipeWire's
//! library is loaded when it is first needed rather than linked, so the app starts on a computer
//! without it; one whose desktop shares its screen has it.
//!
//! PipeWire's messages are "pods", which its headers build and read in macros a library does not
//! hold: `pod` below writes and reads the few this needs.
use super::Newest;
use anyhow::{anyhow, ensure, Context, Result};
use image::RgbaImage;
use libloading::{Library, Symbol};
use std::{
    ffi::{c_char, c_int, c_void, CStr},
    os::fd::{IntoRawFd, OwnedFd},
    ptr::{null, null_mut},
    sync::{Mutex, OnceLock},
};

/// What a stream calls as things happen to it: `struct pw_stream_events`, version 2.
#[repr(C)]
struct Events {
    version: u32,
    destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    state_changed: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int, *const c_char)>,
    control_info: Option<unsafe extern "C" fn()>,
    io_changed: Option<unsafe extern "C" fn()>,
    param_changed: Option<unsafe extern "C" fn(*mut c_void, u32, *const u32)>,
    add_buffer: Option<unsafe extern "C" fn()>,
    remove_buffer: Option<unsafe extern "C" fn()>,
    process: Option<unsafe extern "C" fn(*mut c_void)>,
    drained: Option<unsafe extern "C" fn()>,
    command: Option<unsafe extern "C" fn()>,
    trigger_done: Option<unsafe extern "C" fn()>,
}

static EVENTS: Events = Events {
    version: 2,
    destroy: None,
    state_changed: Some(state_changed),
    control_info: None,
    io_changed: None,
    param_changed: Some(param_changed),
    add_buffer: None,
    remove_buffer: None,
    process: Some(process),
    drained: None,
    command: None,
    trigger_done: None,
};

/// `struct pw_buffer`, as far as it is read.
#[repr(C)]
struct StreamBuffer {
    buffer: *const Buffer,
}

/// `struct spa_buffer`.
#[repr(C)]
struct Buffer {
    n_metas: u32,
    n_datas: u32,
    metas: *const Meta,
    datas: *const Data,
}

/// `struct spa_meta`.
#[repr(C)]
struct Meta {
    kind: u32,
    size: u32,
    data: *const c_void,
}

/// `struct spa_data`.
#[repr(C)]
struct Data {
    kind: u32,
    flags: u32,
    fd: i64,
    offset: u32,
    size: u32,
    data: *const u8,
    chunk: *const Chunk,
}

/// `struct spa_chunk`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Chunk {
    offset: u32,
    size: u32,
    stride: i32,
    flags: i32,
}

/// `struct spa_meta_region`: the part of a buffer the picture is in, as x, y, width and height.
#[repr(C)]
#[derive(Clone, Copy)]
struct Crop {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

const META_CROP: u32 = 2;
const CHUNK_CORRUPTED: i32 = 1;
const STATE_ERROR: c_int = -1;
const STATE_UNCONNECTED: c_int = 0;
const DIRECTION_INPUT: c_int = 0;
/// Connect by itself, map its buffers into memory, and end with what it is connected to.
const FLAGS: c_int = 1 | 4 | 128;

/// The parts of PipeWire's library this uses, looked up once.
struct Api {
    loop_new: unsafe extern "C" fn(*const c_char, *const c_void) -> *mut c_void,
    loop_get: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
    loop_start: unsafe extern "C" fn(*mut c_void) -> c_int,
    loop_stop: unsafe extern "C" fn(*mut c_void),
    loop_destroy: unsafe extern "C" fn(*mut c_void),
    loop_lock: unsafe extern "C" fn(*mut c_void),
    loop_unlock: unsafe extern "C" fn(*mut c_void),
    context_new: unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void,
    context_connect_fd: unsafe extern "C" fn(*mut c_void, c_int, *mut c_void, usize) -> *mut c_void,
    context_destroy: unsafe extern "C" fn(*mut c_void),
    core_disconnect: unsafe extern "C" fn(*mut c_void) -> c_int,
    properties: unsafe extern "C" fn(*const c_char) -> *mut c_void,
    stream_new: unsafe extern "C" fn(*mut c_void, *const c_char, *mut c_void) -> *mut c_void,
    stream_listen: unsafe extern "C" fn(*mut c_void, *mut [usize; 6], *const Events, *mut c_void),
    stream_connect:
        unsafe extern "C" fn(*mut c_void, c_int, u32, c_int, *mut *const u32, u32) -> c_int,
    stream_update: unsafe extern "C" fn(*mut c_void, *mut *const u32, u32) -> c_int,
    stream_take: unsafe extern "C" fn(*mut c_void) -> *mut StreamBuffer,
    stream_give: unsafe extern "C" fn(*mut c_void, *mut StreamBuffer) -> c_int,
    stream_destroy: unsafe extern "C" fn(*mut c_void),
}

impl Api {
    fn get() -> Result<&'static Self> {
        static API: OnceLock<Result<Api, String>> = OnceLock::new();
        API.get_or_init(|| Self::load().map_err(|e| format!("{e:#}")))
            .as_ref()
            .map_err(|e| anyhow!("{e}"))
    }

    fn load() -> Result<Self> {
        // Safety: PipeWire's library runs nothing of note as it loads, and each function is
        // looked up under its own name, with the signature its header gives it.
        unsafe {
            let library = Library::new("libpipewire-0.3.so.0")
                .context("Sharing the screen needs PipeWire, whose library was not found")?;
            // Never unloaded: the functions below are kept for good.
            let library: &'static Library = Box::leak(Box::new(library));
            fn of<T: Copy>(library: &'static Library, name: &str) -> Result<T> {
                // Safety: as above.
                let found: Symbol<T> = unsafe { library.get(name.as_bytes())? };
                Ok(*found)
            }
            let init: unsafe extern "C" fn(*mut c_int, *mut *mut *mut c_char) =
                of(library, "pw_init")?;
            init(null_mut(), null_mut());
            Ok(Self {
                loop_new: of(library, "pw_thread_loop_new")?,
                loop_get: of(library, "pw_thread_loop_get_loop")?,
                loop_start: of(library, "pw_thread_loop_start")?,
                loop_stop: of(library, "pw_thread_loop_stop")?,
                loop_destroy: of(library, "pw_thread_loop_destroy")?,
                loop_lock: of(library, "pw_thread_loop_lock")?,
                loop_unlock: of(library, "pw_thread_loop_unlock")?,
                context_new: of(library, "pw_context_new")?,
                context_connect_fd: of(library, "pw_context_connect_fd")?,
                context_destroy: of(library, "pw_context_destroy")?,
                core_disconnect: of(library, "pw_core_disconnect")?,
                properties: of(library, "pw_properties_new_string")?,
                stream_new: of(library, "pw_stream_new")?,
                stream_listen: of(library, "pw_stream_add_listener")?,
                stream_connect: of(library, "pw_stream_connect")?,
                stream_update: of(library, "pw_stream_update_params")?,
                stream_take: of(library, "pw_stream_dequeue_buffer")?,
                stream_give: of(library, "pw_stream_queue_buffer")?,
                stream_destroy: of(library, "pw_stream_destroy")?,
            })
        }
    }
}

/// What the stream's callbacks, all on PipeWire's thread, work with.
struct Heard {
    api: &'static Api,
    stream: *mut c_void,
    format: Option<Format>,
    newest: Newest,
    problem: Mutex<Option<String>>,
}

/// A stream being read. Dropping it disconnects.
pub struct Stream {
    api: &'static Api,
    thread: *mut c_void,
    context: *mut c_void,
    core: *mut c_void,
    stream: *mut c_void,
    /// `struct spa_hook`, which PipeWire links into its list of listeners, so it stays put.
    hook: Box<[usize; 6]>,
    heard: *mut Heard,
}

// Safety: the pointers are used only by `open` and `drop`, with PipeWire's thread locked or
// stopped, and it does not mind which thread does so.
unsafe impl Send for Stream {}

impl Stream {
    /// Reads the stream `node` of the PipeWire at `remote`, keeping its newest frame in `newest`.
    pub fn open(remote: OwnedFd, node: u32, newest: Newest) -> Result<Self> {
        let api = Api::get()?;
        // Safety: the calls are those of PipeWire's own examples, in their order. Whatever has
        // been made by the time one fails, `Drop` takes apart, skipping what is still null.
        unsafe {
            let mut opened = Self {
                api,
                thread: (api.loop_new)(c"crtsim live".as_ptr(), null()),
                context: null_mut(),
                core: null_mut(),
                stream: null_mut(),
                hook: Box::new([0; 6]),
                heard: Box::into_raw(Box::new(Heard {
                    api,
                    stream: null_mut(),
                    format: None,
                    newest,
                    problem: Mutex::new(None),
                })),
            };
            ensure!(!opened.thread.is_null(), "PipeWire did not start");
            opened.context = (api.context_new)((api.loop_get)(opened.thread), null_mut(), 0);
            ensure!(!opened.context.is_null(), "PipeWire did not start");
            ensure!(
                (api.loop_start)(opened.thread) == 0,
                "PipeWire did not start"
            );
            (api.loop_lock)(opened.thread);
            let connected = opened.connect(remote, node);
            (api.loop_unlock)(opened.thread);
            connected?;
            Ok(opened)
        }
    }

    /// Connects to the stream `node`. PipeWire's thread is locked meanwhile.
    unsafe fn connect(&mut self, remote: OwnedFd, node: u32) -> Result<()> {
        let api = self.api;
        // Safety: as for `open`. PipeWire closes `remote`, whether or not it connects.
        unsafe {
            self.core = (api.context_connect_fd)(self.context, remote.into_raw_fd(), null_mut(), 0);
            ensure!(!self.core.is_null(), "Cannot reach PipeWire");
            let properties = (api.properties)(
                c"media.type=Video media.category=Capture media.role=Screen".as_ptr(),
            );
            self.stream = (api.stream_new)(self.core, c"CRTSim Renderer".as_ptr(), properties);
            ensure!(!self.stream.is_null(), "PipeWire gave no stream");
            (*self.heard).stream = self.stream;
            (api.stream_listen)(
                self.stream,
                &raw mut *self.hook,
                &raw const EVENTS,
                self.heard.cast(),
            );
            let offered = pod::offered_formats();
            let mut params = [offered.as_ptr()];
            let connected = (api.stream_connect)(
                self.stream,
                DIRECTION_INPUT,
                node,
                FLAGS,
                params.as_mut_ptr(),
                1,
            );
            ensure!(connected >= 0, "Cannot connect to what is shared");
        }
        Ok(())
    }

    /// Why the stream has ended, once it has.
    pub fn problem(&self) -> Option<String> {
        // Safety: `heard` lives as long as this, and the one field read is behind a lock.
        let problem = unsafe { &(*self.heard).problem };
        problem.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        let api = self.api;
        // Safety: once its thread has stopped nothing else uses any of these, and each is taken
        // apart before what it was made from.
        unsafe {
            if !self.thread.is_null() {
                (api.loop_stop)(self.thread);
            }
            if !self.stream.is_null() {
                (api.stream_destroy)(self.stream);
            }
            if !self.core.is_null() {
                (api.core_disconnect)(self.core);
            }
            if !self.context.is_null() {
                (api.context_destroy)(self.context);
            }
            if !self.thread.is_null() {
                (api.loop_destroy)(self.thread);
            }
            drop(Box::from_raw(self.heard));
        }
    }
}

unsafe extern "C" fn state_changed(
    heard: *mut c_void,
    old: c_int,
    state: c_int,
    error: *const c_char,
) {
    // Safety: `heard` is what `connect` gave, which outlives the stream; `error` is null or text.
    unsafe {
        let ended = state == STATE_ERROR || (state == STATE_UNCONNECTED && old > 0);
        if !ended {
            return;
        }
        let said = if error.is_null() {
            "it is no longer shared".to_owned()
        } else {
            CStr::from_ptr(error).to_string_lossy().into_owned()
        };
        let problem = &(*heard.cast::<Heard>()).problem;
        *problem.lock().unwrap_or_else(|e| e.into_inner()) = Some(said);
    }
}

unsafe extern "C" fn param_changed(heard: *mut c_void, id: u32, param: *const u32) {
    // Safety: as for `state_changed`. A pod's first word is the length of what follows its
    // header, and it is aligned to eight bytes.
    unsafe {
        if id != pod::PARAM_FORMAT || param.is_null() {
            return;
        }
        let heard = &mut *heard.cast::<Heard>();
        let words = 2 + (*param as usize).div_ceil(4);
        heard.format = pod::format(std::slice::from_raw_parts(param, words));
        if heard.format.is_none() {
            return;
        }
        // Memory that can be read, not a texture on the graphics card; and which part of it the
        // picture is in, since a window's may be larger than the window.
        let (buffers, crop) = (pod::buffers(), pod::crop());
        let mut params = [buffers.as_ptr(), crop.as_ptr()];
        (heard.api.stream_update)(heard.stream, params.as_mut_ptr(), 2);
    }
}

unsafe extern "C" fn process(heard: *mut c_void) {
    // Safety: as for `state_changed`; a buffer is the stream's to read until it is given back.
    unsafe {
        let heard = &*heard.cast::<Heard>();
        // Only the newest of the frames waiting is of use.
        let mut newest = null_mut::<StreamBuffer>();
        loop {
            let next = (heard.api.stream_take)(heard.stream);
            if next.is_null() {
                break;
            }
            if !newest.is_null() {
                (heard.api.stream_give)(heard.stream, newest);
            }
            newest = next;
        }
        if newest.is_null() {
            return;
        }
        if let Some(raw) = heard.format.and_then(|format| copied(newest, format)) {
            heard.newest.put(raw);
        }
        (heard.api.stream_give)(heard.stream, newest);
    }
}

/// The frame in `buffer`, or none if it holds only news of the pointer, or is damaged.
unsafe fn copied(buffer: *const StreamBuffer, format: Format) -> Option<Raw> {
    // Safety: the caller holds the buffer, whose parts are as many and as large as it says.
    unsafe {
        let buffer = &*(*buffer).buffer;
        let data = (buffer.n_datas > 0).then(|| &*buffer.datas)?;
        if data.data.is_null() || data.chunk.is_null() {
            return None;
        }
        let chunk = *data.chunk;
        if chunk.size == 0 || chunk.flags & CHUNK_CORRUPTED != 0 {
            return None;
        }
        let crop = (0..buffer.n_metas as usize)
            .map(|n| &*buffer.metas.add(n))
            .find(|meta| {
                meta.kind == META_CROP
                    && meta.size as usize >= size_of::<Crop>()
                    && !meta.data.is_null()
            })
            .map(|meta| *meta.data.cast::<Crop>());
        let held = std::slice::from_raw_parts(data.data, data.size as usize);
        Raw::cut(held, chunk.offset, chunk.stride, format, crop)
    }
}

/// How a stream's frames are laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Format {
    /// Where red, green and blue are among a pixel's four bytes.
    channels: [usize; 3],
    width: u32,
    height: u32,
}

/// A frame as the desktop wrote it, still to be put in order.
pub struct Raw {
    bytes: Vec<u8>,
    channels: [usize; 3],
    width: u32,
    height: u32,
}

impl Raw {
    /// The picture in `held`: rows `stride` bytes apart from `offset` on, only the part in `crop`
    /// if that names one. None if it does not fit in what is held.
    fn cut(
        held: &[u8],
        offset: u32,
        stride: i32,
        format: Format,
        crop: Option<Crop>,
    ) -> Option<Self> {
        let whole = Crop {
            x: 0,
            y: 0,
            width: format.width,
            height: format.height,
        };
        let crop = crop
            .filter(|c| c.width > 0 && c.height > 0)
            .unwrap_or(whole);
        let (x, y) = (usize::try_from(crop.x).ok()?, usize::try_from(crop.y).ok()?);
        let row = crop.width as usize * 4;
        let stride = match usize::try_from(stride).ok()? {
            0 => format.width as usize * 4,
            stride => stride,
        };
        if x + crop.width as usize > format.width as usize
            || y + crop.height as usize > format.height as usize
        {
            return None;
        }
        let mut bytes = Vec::with_capacity(row * crop.height as usize);
        for line in y..y + crop.height as usize {
            let start = offset as usize + line * stride + x * 4;
            bytes.extend_from_slice(held.get(start..start + row)?);
        }
        Some(Self {
            bytes,
            channels: format.channels,
            width: crop.width,
            height: crop.height,
        })
    }

    /// The picture, its longest side no more than `longest`.
    pub fn picture(mut self, longest: u32) -> Option<RgbaImage> {
        let [r, g, b] = self.channels;
        for pixel in self.bytes.as_chunks_mut::<4>().0 {
            *pixel = [pixel[r], pixel[g], pixel[b], 255];
        }
        let picture = RgbaImage::from_raw(self.width, self.height, self.bytes)?;
        let most = self.width.max(self.height);
        if most <= longest {
            return Some(picture);
        }
        let to =
            |side: u32| ((f64::from(side) * f64::from(longest) / f64::from(most)) as u32).max(1);
        Some(image::imageops::thumbnail(
            &picture,
            to(self.width),
            to(self.height),
        ))
    }
}

/// The few of PipeWire's messages this writes and reads. A pod is its length in bytes and its
/// type, a word each, and then its contents, filled out to an even number of words.
mod pod {
    use super::Format;

    pub const PARAM_FORMAT: u32 = 4;
    const PARAM_ENUM_FORMAT: u32 = 3;
    const PARAM_BUFFERS: u32 = 5;
    const PARAM_META: u32 = 6;
    const OBJECT_FORMAT: u32 = 0x4_0003;
    const OBJECT_BUFFERS: u32 = 0x4_0004;
    const OBJECT_META: u32 = 0x4_0005;
    const ID: u32 = 3;
    const INT: u32 = 4;
    const RECTANGLE: u32 = 10;
    const FRACTION: u32 = 11;
    const OBJECT: u32 = 15;
    const CHOICE: u32 = 19;
    const RANGE: u32 = 1;
    const ENUM: u32 = 3;
    const FLAGS: u32 = 4;
    const MEDIA_TYPE: u32 = 1;
    const MEDIA_SUBTYPE: u32 = 2;
    const VIDEO_FORMAT: u32 = 0x2_0001;
    const VIDEO_SIZE: u32 = 0x2_0003;
    const VIDEO_FRAMERATE: u32 = 0x2_0004;
    /// The layouts read, and where each has its red, green and blue: BGRx, BGRA, RGBx, RGBA,
    /// xRGB and xBGR.
    const LAYOUTS: [(u32, [usize; 3]); 6] = [
        (8, [2, 1, 0]),
        (12, [2, 1, 0]),
        (7, [0, 1, 2]),
        (11, [0, 1, 2]),
        (9, [1, 2, 3]),
        (10, [3, 2, 1]),
    ];

    /// A pod of `kind` holding `words`. As a vector of double words, it is aligned as PipeWire
    /// reads it.
    pub struct Pod(Vec<u64>);

    impl Pod {
        pub fn as_ptr(&self) -> *const u32 {
            self.0.as_ptr().cast()
        }

        #[cfg(test)]
        fn words(&self) -> Vec<u32> {
            // Safety: a double word is two words, in the order they were put there.
            unsafe { std::slice::from_raw_parts(self.as_ptr(), self.0.len() * 2) }.to_vec()
        }
    }

    fn pod(kind: u32, words: &[u32]) -> Vec<u32> {
        let mut pod = vec![words.len() as u32 * 4, kind];
        pod.extend(words);
        pod.resize(pod.len().next_multiple_of(2), 0);
        pod
    }

    /// A choice of values of `kind`, the one preferred first.
    fn choice(how: u32, kind: u32, values: &[&[u32]]) -> Vec<u32> {
        let each = values[0].len() as u32 * 4;
        let mut words = vec![how, 0, each, kind];
        words.extend(values.iter().copied().flatten());
        pod(CHOICE, &words)
    }

    fn object(kind: u32, id: u32, properties: &[(u32, Vec<u32>)]) -> Pod {
        let mut words = vec![kind, id];
        for (key, value) in properties {
            words.extend([*key, 0]);
            words.extend(value);
        }
        let words = pod(OBJECT, &words);
        let pairs = words.as_chunks::<2>().0;
        // Safety: two words have the size of a double word, and any bits are one.
        Pod(pairs
            .iter()
            .map(|pair| unsafe { std::mem::transmute::<[u32; 2], u64>(*pair) })
            .collect())
    }

    /// Raw video in any of the layouts read, at any size and rate.
    pub fn offered_formats() -> Pod {
        let mut formats: Vec<&[u32]> = vec![std::slice::from_ref(&LAYOUTS[0].0)];
        formats.extend(LAYOUTS.iter().map(|(id, _)| std::slice::from_ref(id)));
        object(
            OBJECT_FORMAT,
            PARAM_ENUM_FORMAT,
            &[
                (MEDIA_TYPE, pod(ID, &[2])),
                (MEDIA_SUBTYPE, pod(ID, &[1])),
                (VIDEO_FORMAT, choice(ENUM, ID, &formats)),
                (
                    VIDEO_SIZE,
                    choice(RANGE, RECTANGLE, &[&[1920, 1080], &[1, 1], &[16384, 16384]]),
                ),
                (
                    VIDEO_FRAMERATE,
                    choice(RANGE, FRACTION, &[&[60, 1], &[0, 1], &[1000, 1]]),
                ),
            ],
        )
    }

    /// Buffers in memory: a pointer, or a file to map.
    pub fn buffers() -> Pod {
        const DATA_TYPE: u32 = 6;
        let kinds = (1 << 1) | (1 << 2);
        let kinds = choice(FLAGS, INT, &[&[kinds]]);
        object(OBJECT_BUFFERS, PARAM_BUFFERS, &[(DATA_TYPE, kinds)])
    }

    /// Each buffer's crop alongside it.
    pub fn crop() -> Pod {
        let size = size_of::<super::Crop>() as u32;
        object(
            OBJECT_META,
            PARAM_META,
            &[(1, pod(ID, &[super::META_CROP])), (2, pod(INT, &[size]))],
        )
    }

    /// The format a stream has settled on, or none if it is not one that was offered.
    pub fn format(words: &[u32]) -> Option<Format> {
        let [length, OBJECT, OBJECT_FORMAT, _, rest @ ..] = words else {
            return None;
        };
        let mut rest = rest.get(..(*length as usize / 4).checked_sub(2)?)?;
        let (mut channels, mut size) = (None, None);
        while let [key, _, length, kind, after @ ..] = rest {
            let held = *length as usize / 4;
            let mut value = after.get(..held)?;
            // A value may come as a choice with nothing left to choose.
            if *kind == CHOICE {
                value = value.get(4..)?;
            }
            match (*key, value) {
                (VIDEO_FORMAT, [id, ..]) => {
                    channels = LAYOUTS.iter().find(|(layout, _)| layout == id);
                }
                (VIDEO_SIZE, [width, height, ..]) => size = Some((*width, *height)),
                _ => {}
            }
            rest = after.get(held.next_multiple_of(2)..).unwrap_or_default();
        }
        let (width, height) = size.filter(|(width, height)| *width > 0 && *height > 0)?;
        Some(Format {
            channels: channels?.1,
            width,
            height,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_format_is_read_as_it_is_written() {
            let settled = object(
                OBJECT_FORMAT,
                PARAM_FORMAT,
                &[
                    (MEDIA_TYPE, pod(ID, &[2])),
                    (VIDEO_FORMAT, pod(ID, &[11])),
                    (VIDEO_SIZE, choice(0, RECTANGLE, &[&[640, 480]])),
                    (VIDEO_FRAMERATE, pod(FRACTION, &[0, 1])),
                ],
            );
            let read = format(&settled.words()).unwrap();
            assert_eq!((read.width, read.height), (640, 480));
            assert_eq!(read.channels, [0, 1, 2]);
            // What is offered reads as its first choice.
            let first = format(&offered_formats().words()).unwrap();
            assert_eq!((first.width, first.height), (1920, 1080));
            assert_eq!(first.channels, [2, 1, 0]);
        }

        #[test]
        fn a_format_cut_short_is_none() {
            let words = offered_formats().words();
            for length in 0..words.len() {
                assert_eq!(format(&words[..length]), None, "{length}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORMAT: Format = Format {
        channels: [2, 1, 0],
        width: 3,
        height: 2,
    };

    #[test]
    fn a_picture_is_cut_from_padded_rows_in_its_own_order() {
        // Two rows of three pixels, 16 bytes apart, after 4 bytes of something else.
        let held: Vec<u8> = (0..36).collect();
        let whole = Raw::cut(&held, 4, 16, FORMAT, None).unwrap();
        let picture = whole.picture(100).unwrap();
        assert_eq!(picture.dimensions(), (3, 2));
        assert_eq!(picture.get_pixel(0, 0).0, [6, 5, 4, 255]);
        assert_eq!(picture.get_pixel(2, 1).0, [30, 29, 28, 255]);
        let crop = Crop {
            x: 1,
            y: 1,
            width: 2,
            height: 1,
        };
        let part = Raw::cut(&held, 4, 16, FORMAT, Some(crop)).unwrap();
        let picture = part.picture(100).unwrap();
        assert_eq!(picture.dimensions(), (2, 1));
        assert_eq!(picture.get_pixel(0, 0).0, [26, 25, 24, 255]);
    }

    #[test]
    fn a_picture_larger_than_what_holds_it_is_none() {
        assert!(Raw::cut(&[0; 23], 0, 12, FORMAT, None).is_none());
        assert!(Raw::cut(&[0; 24], 0, 12, FORMAT, None).is_some());
        assert!(Raw::cut(&[0; 24], 0, -12, FORMAT, None).is_none());
        let outside = Crop {
            x: 2,
            y: 0,
            width: 2,
            height: 2,
        };
        assert!(Raw::cut(&[0; 64], 0, 16, FORMAT, Some(outside)).is_none());
    }

    #[test]
    fn a_large_picture_is_read_no_larger_than_it_is_of_use() {
        let format = Format {
            width: 400,
            height: 100,
            ..FORMAT
        };
        let raw = Raw::cut(&vec![9; 160_000], 0, 0, format, None).unwrap();
        assert_eq!(raw.picture(200).unwrap().dimensions(), (200, 50));
    }
}
