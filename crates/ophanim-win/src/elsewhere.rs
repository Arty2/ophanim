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
}
