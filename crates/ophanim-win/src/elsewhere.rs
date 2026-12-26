//! What the Windows modules offer, on systems that aren't Windows.

pub mod crash {
    use std::path::PathBuf;

    pub fn install(_folder: PathBuf, _version: &str) {}

    pub fn exe_base() -> usize {
        0
    }

    pub fn windows_records_since(_unix_secs: u64) -> Vec<String> {
        Vec::new()
    }
}

pub mod devices {
    use ophanim_core::devices::Device;

    pub fn connected() -> Vec<Device> {
        Vec::new()
    }
}

pub mod gamepad {
    use ophanim_core::pad::Pad;

    pub fn read(_pad: usize) -> Option<Pad> {
        None
    }
}

pub mod helper {
    use std::process::Child;

    #[derive(Debug)]
    pub struct Limits;

    /// # Errors
    /// None here: there are no limits.
    pub fn limit(_child: &Child, _memory: usize) -> std::io::Result<Limits> {
        Ok(Limits)
    }

    pub fn fail_quietly() {}
}

pub mod http {
    use ophanim_core::update::Fetch;

    /// # Errors
    /// Always: there's no build to update to.
    pub fn fetch(_what: &Fetch, _progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
        Err("only on Windows".to_owned())
    }
}

/// In the clear, for Seraphim's `demo` server, which only this PC can reach. Nothing is locked.
pub mod link {
    use std::io::{self, Read, Write};
    use std::net::{SocketAddrV4, TcpStream};
    use std::time::Duration;

    use ophanim_core::link::Print;

    #[derive(Debug)]
    pub struct Stream(TcpStream);

    impl Stream {
        /// # Errors
        /// The socket is gone.
        pub fn set_wait(&self, wait: Duration) -> io::Result<()> {
            self.0.set_read_timeout(Some(wait))
        }
    }

    impl Read for Stream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.read(buf)
        }
    }

    impl Write for Stream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.0.flush()
        }
    }

    /// # Errors
    /// There's no server, or it's on another PC.
    pub fn connect(address: SocketAddrV4, wait: Duration) -> io::Result<(Stream, Print)> {
        if !address.ip().is_loopback() {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let socket = TcpStream::connect_timeout(&address.into(), wait)?;
        socket.set_read_timeout(Some(wait))?;
        socket.set_write_timeout(Some(wait))?;
        Ok((Stream(socket), Print::of(b"in the clear")))
    }

    /// # Errors
    /// None here.
    pub fn lock(secret: &[u8]) -> io::Result<Vec<u8>> {
        Ok(secret.to_vec())
    }

    /// # Errors
    /// None here.
    pub fn unlock(locked: &[u8]) -> io::Result<Vec<u8>> {
        Ok(locked.to_vec())
    }
}

pub mod os {
    use ophanim_core::devices::Display;

    pub fn windows_build() -> Option<u32> {
        None
    }

    pub fn pointer() -> Option<(i32, i32)> {
        None
    }

    pub fn displays() -> Vec<Display> {
        Vec::new()
    }

    /// As Linux tells it, for development.
    pub fn usage() -> Option<(f64, u64)> {
        let read = |file| std::fs::read_to_string(file).ok();
        let stat = read("/proc/self/stat")?;
        // After the name, which can hold anything: hundredths of a second as the 12th and 13th.
        let mut times = stat.rsplit(')').next()?.split_whitespace().skip(11);
        let mut time = || times.next()?.parse::<f64>().ok();
        let spent = (time()? + time()?) / 100.0;
        let pages: u64 = read("/proc/self/statm")?.split(' ').nth(1)?.parse().ok()?;
        Some((spent, pages * 4096))
    }
}

pub mod pairing {
    /// Why no remote was paired.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Failed {
        NoBluetooth,
        NoneFound,
        Refused,
        NotKept,
    }

    /// # Errors
    /// Always: pairing is Windows' own.
    pub fn pair() -> Result<(), Failed> {
        Err(Failed::NoBluetooth)
    }
}

pub mod remote {
    use std::io;
    use std::time::Duration;

    #[derive(Debug)]
    pub struct Remote;

    impl Remote {
        pub fn all() -> Vec<Self> {
            Vec::new()
        }

        /// # Errors
        /// Always: there's none here.
        pub fn write(&mut self, _message: &[u8]) -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }

        /// # Errors
        /// Always: there's none here.
        pub fn read(&mut self, _wait: Duration) -> io::Result<Option<&[u8]>> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }
}

pub mod sound {
    /// Nothing is heard, which is as it should be.
    pub fn play(_wav: Option<Vec<u8>>, _repeats: bool) -> bool {
        true
    }
}

pub mod speech {
    use std::sync::atomic::AtomicBool;

    use ophanim_core::speech::Phrase;

    /// Why it can't listen.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Failed {
        NoMicrophone,
        NoEnglish,
        Other(i32),
    }

    /// # Errors
    /// Always: the recognizer is Windows' own.
    pub fn listen(_phrases: &[Phrase], _stop: &AtomicBool) -> Result<Option<String>, Failed> {
        Err(Failed::NoMicrophone)
    }
}

/// By `ffmpeg`, if it's there: only for development.
pub mod video {
    use std::io::{self, Read as _};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::Duration;

    const RATE: u32 = 25;

    #[derive(Debug)]
    pub struct Video {
        path: PathBuf,
        size: [u32; 2],
        child: Child,
        count: u32,
    }

    impl Drop for Video {
        fn drop(&mut self) {
            // It may be gone already.
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    fn start(path: &Path, [w, h]: [u32; 2]) -> io::Result<Child> {
        let mut command = Command::new("ffmpeg");
        command.args(["-v", "error", "-nostdin", "-i"]).arg(path);
        command.args(["-vf", &format!("fps={RATE},scale={w}:{h}")]);
        command.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        let command = command.stdin(Stdio::null()).stderr(Stdio::null());
        command.stdout(Stdio::piped()).spawn()
    }

    impl Video {
        /// # Errors
        /// `ffmpeg` isn't there, or can't read it.
        pub fn open(path: &Path, most: u32) -> io::Result<Self> {
            let mut command = Command::new("ffprobe");
            command.args(["-v", "error", "-select_streams", "v:0", "-of", "csv=p=0"]);
            command.args(["-show_entries", "stream=width,height"]);
            let said = String::from_utf8(command.arg(path).output()?.stdout);
            let said = said.unwrap_or_default();
            let mut sides = said.trim().split(',').filter_map(|v| v.parse::<u32>().ok());
            let (Some(w), Some(h)) = (sides.next(), sides.next()) else {
                return Err(io::ErrorKind::InvalidData.into());
            };
            let part = (f64::from(most) / f64::from(w.max(h).max(1))).min(1.0);
            let size = [w, h].map(|v| ((f64::from(v) * part) as u32 / 2 * 2).max(2));
            Ok(Self {
                path: path.to_owned(),
                size,
                child: start(path, size)?,
                count: 0,
            })
        }

        pub fn size(&self) -> [u32; 2] {
            self.size
        }

        /// # Errors
        /// `ffmpeg` is gone.
        pub fn read(&mut self) -> io::Result<Option<(Duration, Vec<u8>)>> {
            let out = self
                .child
                .stdout
                .as_mut()
                .ok_or(io::ErrorKind::BrokenPipe)?;
            let mut pixels = vec![0; (self.size[0] * self.size[1] * 4) as usize];
            match out.read_exact(&mut pixels) {
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                other => other?,
            }
            let time = Duration::from_secs(self.count.into()) / RATE;
            self.count += 1;
            Ok(Some((time, pixels)))
        }

        /// # Errors
        /// `ffmpeg` can't be started again.
        pub fn rewind(&mut self) -> io::Result<()> {
            let next = start(&self.path, self.size)?;
            drop((self.child.kill(), self.child.wait()));
            self.child = next;
            self.count = 0;
            Ok(())
        }
    }
}
