//! A video's frames, by Windows' own Media Foundation: MP4 with H.264, and what else Windows
//! has a decoder for. Without its sound.

use std::path::Path;
use std::time::Duration;

use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaType, IMFSourceReader, MF_API_VERSION, MF_MT_DEFAULT_STRIDE,
    MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_SDK_VERSION,
    MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
    MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFSTARTUP_LITE, MFShutdown,
    MFStartup, MFVideoFormat_RGB32,
};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{Error, GUID, HSTRING, Result};

const _: () = assert!(MF_VERSION == MF_SDK_VERSION << 16 | MF_API_VERSION);
/// The largest side a frame may come with, pixels.
const LARGEST: u32 = 8192;
/// A frame's time is in tenths of a microsecond.
const TICK: u64 = 100;
const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// COM and Media Foundation on this thread, until it's dropped.
#[derive(Debug)]
struct Started;

impl Started {
    fn new() -> Result<Self> {
        // SAFETY: matched by the `CoUninitialize` in `drop`, or here.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        // SAFETY: matched by the `MFShutdown` in `drop`.
        if let Err(e) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) } {
            // SAFETY: matches the `CoInitializeEx` above.
            unsafe { CoUninitialize() };
            return Err(e);
        }
        Ok(Self)
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        // SAFETY: both were started once by `new`. `Video` lets go of its reader before this.
        unsafe {
            // At the end there's nothing to do about an error.
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

/// A video being read, frame by frame. It stays on the thread that opened it.
#[derive(Debug)]
pub struct Video {
    reader: IMFSourceReader,
    /// The size frames are given in.
    size: [u32; 2],
    /// The size they come in, which may change on the way.
    comes: [u32; 2],
    /// Bytes from one row to the next; below 0 if the last comes first.
    stride: i32,
    /// Last, so that it's dropped after the reader.
    _started: Started,
}

impl Video {
    /// Opens the video in a file, whose frames come no longer than `most` pixels if Windows can
    /// make them smaller.
    ///
    /// # Errors
    /// It isn't a video, or Windows can't decode it.
    pub fn open(path: &Path, most: u32) -> std::io::Result<Self> {
        Ok(Self::start(path, most)?)
    }

    fn start(path: &Path, most: u32) -> Result<Self> {
        let started = Started::new()?;
        let mut attributes: Option<IMFAttributes> = None;
        // SAFETY: writes one new object into `attributes`, which is alive.
        unsafe { MFCreateAttributes(&raw mut attributes, 1) }?;
        let attributes = attributes.ok_or_else(Error::empty)?;
        // SAFETY: a number set on an object of ours. It lets the reader make other colors
        // and sizes of the frames.
        unsafe { attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1) }?;
        // SAFETY: the name is a whole string that outlives the call.
        let reader = unsafe { MFCreateSourceReaderFromURL(&HSTRING::from(path), &attributes) }?;
        // SAFETY: these streams exist or give an error.
        unsafe {
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(VIDEO, true)
        }?;
        // SAFETY: the first type of a stream, or an error.
        let own = unsafe { reader.GetNativeMediaType(VIDEO, 0) }?;
        let [w, h] = size_of_frames(&own)?;
        let part = (f64::from(most) / f64::from(w.max(h))).min(1.0);
        // Even, as most video is.
        let small = [w, h].map(|v| ((f64::from(v) * part) as u32 / 2 * 2).max(2));
        // Where Windows can't make them smaller, they come as they are.
        ask_for(&reader, Some(small)).or_else(|_why| ask_for(&reader, None))?;
        // What it is in the end may be something else.
        let (size, stride) = layout(&reader)?;
        Ok(Self {
            reader,
            size,
            comes: size,
            stride,
            _started: started,
        })
    }

    /// The width and height of its frames, pixels.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// The next frame, as red, green, blue and alpha, and when it's due; `None` after the last.
    ///
    /// # Errors
    /// The file is broken there, or gone.
    pub fn read(&mut self) -> std::io::Result<Option<(Duration, Vec<u8>)>> {
        Ok(self.sample()?)
    }

    fn sample(&mut self) -> Result<Option<(Duration, Vec<u8>)>> {
        loop {
            let (mut flags, mut time, mut sample) = (0, 0, None);
            // SAFETY: the three places written to are alive during the call.
            unsafe {
                self.reader.ReadSample(
                    VIDEO,
                    0,
                    None,
                    Some(&raw mut flags),
                    Some(&raw mut time),
                    Some(&raw mut sample),
                )
            }?;
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(Error::empty());
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                (self.comes, self.stride) = layout(&self.reader)?;
            }
            let Some(sample) = sample else {
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
                // A gap.
                continue;
            };
            // SAFETY: the sample's memory in one piece, which `buffer` keeps alive.
            let buffer = unsafe { sample.ConvertToContiguousBuffer() }?;
            let (mut start, mut long) = (std::ptr::null_mut(), 0);
            // SAFETY: both places are alive; the lock is given back below, on every way.
            unsafe { buffer.Lock(&raw mut start, None, Some(&raw mut long)) }?;
            let pixels = if start.is_null() {
                None
            } else {
                // SAFETY: Windows says there are `long` bytes at `start` until `Unlock`, and
                // the slice is no longer used then.
                let bytes = unsafe { std::slice::from_raw_parts(start, long as usize) };
                self.pixels(bytes)
            };
            // SAFETY: it was locked above.
            unsafe { buffer.Unlock() }?;
            let time = Duration::from_nanos(u64::try_from(time).unwrap_or(0) * TICK);
            return Ok(Some((time, pixels.ok_or_else(Error::empty)?)));
        }
    }

    /// The rows from the top, without what's between them.
    fn pixels(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        let [w, h] = self.comes.map(|v| v as usize);
        let stride = self.stride.unsigned_abs() as usize;
        let mut out = Vec::with_capacity(w * h * 4);
        for row in 0..h {
            let row = if self.stride < 0 { h - 1 - row } else { row };
            let row = bytes.get(row * stride..)?.get(..w * 4)?;
            for p in row.chunks_exact(4) {
                out.extend([p[2], p[1], p[0], 255]);
            }
        }
        if self.comes == self.size {
            return Some(out);
        }
        let [to_w, to_h] = self.size.map(|v| v as usize);
        let mut fitted = Vec::with_capacity(to_w * to_h * 4);
        for y in 0..to_h {
            for x in 0..to_w {
                let at = (y * h / to_h * w + x * w / to_w) * 4;
                fitted.extend_from_slice(out.get(at..at + 4)?);
            }
        }
        Some(fitted)
    }

    /// Goes back to the first frame.
    ///
    /// # Errors
    /// The file can't be gone through again.
    pub fn rewind(&mut self) -> std::io::Result<()> {
        let start = PROPVARIANT::from(0_i64);
        // SAFETY: no format's name means time, and `start` is a time that outlives the call.
        unsafe {
            self.reader
                .SetCurrentPosition(&GUID::zeroed(), &raw const start)
        }?;
        Ok(())
    }
}

/// Has the reader make its frames 32-bit colors, and this large if given.
fn ask_for(reader: &IMFSourceReader, size: Option<[u32; 2]>) -> Result<()> {
    // SAFETY: a new object.
    let wanted = unsafe { MFCreateMediaType() }?;
    let guid = |key: &GUID, value: &GUID| {
        // SAFETY: both are alive during the call, which copies them.
        unsafe { wanted.SetGUID(key, value) }
    };
    guid(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
    guid(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
    if let Some([w, h]) = size {
        let packed = u64::from(w) << 32 | u64::from(h);
        // SAFETY: a number set on an object of ours.
        unsafe { wanted.SetUINT64(&MF_MT_FRAME_SIZE, packed) }?;
    }
    // SAFETY: the reader takes what it needs of the type during the call.
    unsafe { reader.SetCurrentMediaType(VIDEO, None, &wanted) }
}

/// The size its frames come in now, and the bytes from one row to the next.
fn layout(reader: &IMFSourceReader) -> Result<([u32; 2], i32)> {
    // SAFETY: the type of a stream that was given one, or an error.
    let now = unsafe { reader.GetCurrentMediaType(VIDEO) }?;
    let size = size_of_frames(&now)?;
    // SAFETY: reads a number, or gives an error.
    let stride = unsafe { now.GetUINT32(&MF_MT_DEFAULT_STRIDE) };
    // It's a signed number, kept as one without a sign.
    let stride = stride.map_or(size[0] as i32 * 4, u32::cast_signed);
    Ok((size, stride))
}

fn size_of_frames(kind: &IMFMediaType) -> Result<[u32; 2]> {
    // SAFETY: reads a number, or gives an error.
    let packed = unsafe { kind.GetUINT64(&MF_MT_FRAME_SIZE) }?;
    let size = [(packed >> 32) as u32, packed as u32];
    let is_sound = size.iter().all(|v| (1..=LARGEST).contains(v));
    is_sound.then_some(size).ok_or_else(Error::empty)
}
