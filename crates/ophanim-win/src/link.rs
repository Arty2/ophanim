//! A private connection to Seraphim, by Windows' own Schannel, and locking what lets a frame
//! in again with the user's own key.
//!
//! Seraphim makes its certificate itself, so no authority vouches for it. Schannel is told not
//! to look for one, and the certificate's SHA-256 is handed over instead, before anything is
//! sent: who asks compares it with the one it knows. TLS 1.2 only, which is what Seraphim
//! speaks. The server's side of this is Seraphim's `tls.rs`.

use std::ffi::c_void;
use std::io::{self, Read, Write};
use std::net::{SocketAddrV4, TcpStream};
use std::time::{Duration, Instant};

use ophanim_core::link::Print;
use windows::Win32::Foundation::{
    HLOCAL, LocalFree, SEC_E_INCOMPLETE_MESSAGE, SEC_E_OK, SEC_I_CONTEXT_EXPIRED,
    SEC_I_CONTINUE_NEEDED,
};
use windows::Win32::Security::Authentication::Identity as sspi;
use windows::Win32::Security::Credentials::SecHandle;
use windows::Win32::Security::Cryptography as crypt;
use windows::core::PCWSTR;

/// The most a handshake may gather before a whole message.
const MAX_HANDSHAKE: usize = 64 * 1024;
/// What one read asks the socket for.
const CHUNK: usize = 16 * 1024;
/// What the connection has to be.
const WANTED: sspi::ISC_REQ_FLAGS = sspi::ISC_REQ_FLAGS(
    sspi::ISC_REQ_STREAM.0
        | sspi::ISC_REQ_CONFIDENTIALITY.0
        | sspi::ISC_REQ_REPLAY_DETECT.0
        | sspi::ISC_REQ_SEQUENCE_DETECT.0
        | sspi::ISC_REQ_EXTENDED_ERROR.0
        | sspi::ISC_REQ_ALLOCATE_MEMORY.0
        | sspi::ISC_REQ_MANUAL_CRED_VALIDATION.0,
);

fn failed(what: &str, e: &windows::core::Error) -> io::Error {
    io::Error::other(format!("{what}: {:08x} {}", e.code().0, e.message()))
}

/// Connects, and gives the server's certificate, by which it's known. Reading and writing
/// wait no longer than `wait`.
///
/// # Errors
/// There's no server, or it doesn't speak TLS.
pub fn connect(address: SocketAddrV4, wait: Duration) -> io::Result<(Stream, Print)> {
    let socket = TcpStream::connect_timeout(&address.into(), wait)?;
    socket.set_read_timeout(Some(wait))?;
    socket.set_write_timeout(Some(wait))?;
    socket.set_nodelay(true)?;
    let mut s = Stream {
        socket,
        context: Context {
            handle: None,
            credentials: Credentials::new()?,
        },
        sizes: sspi::SecPkgContext_StreamSizes::default(),
        coded: Vec::new(),
        clear: Vec::new(),
        taken: 0,
        ended: false,
    };
    s.handshake(Instant::now() + wait)?;
    let print = s.print()?;
    Ok((s, print))
}

struct Credentials(SecHandle);

impl Credentials {
    fn new() -> io::Result<Self> {
        let mut parameters = [sspi::TLS_PARAMETERS {
            grbitDisabledProtocols: !sspi::SP_PROT_TLS1_2_CLIENT,
            ..Default::default()
        }];
        let flags = sspi::SCH_USE_STRONG_CRYPTO.0
            | sspi::SCH_CRED_MANUAL_CRED_VALIDATION.0
            | sspi::SCH_CRED_NO_DEFAULT_CREDS.0;
        let wanted = sspi::SCH_CREDENTIALS {
            dwVersion: sspi::SCH_CREDENTIALS_VERSION,
            dwFlags: flags,
            cTlsParameters: 1,
            pTlsParameters: parameters.as_mut_ptr(),
            ..Default::default()
        };
        let mut handle = SecHandle::default();
        // SAFETY: `wanted` is what this package takes, and all it points to outlives the call.
        unsafe {
            sspi::AcquireCredentialsHandleW(
                PCWSTR::null(),
                sspi::UNISP_NAME_W,
                sspi::SECPKG_CRED_OUTBOUND,
                None,
                Some((&raw const wanted).cast()),
                None,
                None,
                &mut handle,
                None,
            )
        }
        .map_err(|e| failed("Schannel", &e))?;
        Ok(Self(handle))
    }
}

impl Drop for Credentials {
    fn drop(&mut self) {
        // SAFETY: acquired in `new`, freed once.
        let _ = unsafe { sspi::FreeCredentialsHandle(&self.0) };
    }
}

/// The connection's TLS state.
struct Context {
    handle: Option<SecHandle>,
    /// Kept as long as the context, which was made from it.
    credentials: Credentials,
}

impl Drop for Context {
    fn drop(&mut self) {
        if let Some(h) = &self.handle {
            // SAFETY: made by InitializeSecurityContext, deleted once.
            let _ = unsafe { sspi::DeleteSecurityContext(h) };
        }
    }
}

fn buffer(kind: u32, bytes: &mut [u8]) -> sspi::SecBuffer {
    sspi::SecBuffer {
        cbBuffer: bytes.len() as u32,
        BufferType: kind,
        pvBuffer: bytes.as_mut_ptr().cast(),
    }
}

fn describe(buffers: &mut [sspi::SecBuffer]) -> sspi::SecBufferDesc {
    sspi::SecBufferDesc {
        ulVersion: sspi::SECBUFFER_VERSION,
        cBuffers: buffers.len() as u32,
        pBuffers: buffers.as_mut_ptr(),
    }
}

/// A private connection, for one thread at a time. A read that timed out can be tried again.
pub struct Stream {
    socket: TcpStream,
    context: Context,
    sizes: sspi::SecPkgContext_StreamSizes,
    /// Come from the socket, not decrypted yet.
    coded: Vec<u8>,
    /// Decrypted; `taken` of it read already.
    clear: Vec<u8>,
    taken: usize,
    /// The server said it's done.
    ended: bool,
}

// SAFETY: security contexts and credentials may move between threads; `&mut self` keeps them
// to one at a time.
unsafe impl Send for Stream {}

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stream").finish_non_exhaustive()
    }
}

impl Stream {
    /// How long a read waits from here on.
    ///
    /// # Errors
    /// The socket is gone.
    pub fn set_wait(&self, wait: Duration) -> io::Result<()> {
        self.socket.set_read_timeout(Some(wait))
    }

    /// More from the socket; whether there was any.
    fn receive(&mut self) -> io::Result<bool> {
        let had = self.coded.len();
        self.coded.resize(had + CHUNK, 0);
        let got = self.socket.read(&mut self.coded[had..]);
        self.coded.truncate(had + *got.as_ref().unwrap_or(&0));
        got.map(|n| n > 0)
    }

    fn handshake(&mut self, until: Instant) -> io::Result<()> {
        // Ours comes first.
        let mut state = self.handshake_step()?;
        while state != SEC_E_OK {
            if Instant::now() >= until {
                return Err(io::ErrorKind::TimedOut.into());
            }
            if self.coded.len() > MAX_HANDSHAKE {
                return Err(io::ErrorKind::InvalidData.into());
            }
            if (state == SEC_E_INCOMPLETE_MESSAGE || self.coded.is_empty()) && !self.receive()? {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            state = self.handshake_step()?;
        }
        let handle = self.context.handle.as_ref().ok_or(io::ErrorKind::Other)?;
        // SAFETY: the context is made, and this attribute fills this struct.
        unsafe {
            sspi::QueryContextAttributesW(
                handle,
                sspi::SECPKG_ATTR_STREAM_SIZES,
                (&raw mut self.sizes).cast(),
            )
        }
        .map_err(|e| failed("TLS sizes", &e))
    }

    /// Hands Schannel what came and sends what it answers. Done, more to come, or the
    /// message isn't whole yet.
    fn handshake_step(&mut self) -> io::Result<windows::core::HRESULT> {
        let old = self.context.handle;
        let mut input = [
            buffer(sspi::SECBUFFER_TOKEN, &mut self.coded),
            sspi::SecBuffer::default(),
        ];
        let input = describe(&mut input);
        let mut output = [sspi::SecBuffer {
            BufferType: sspi::SECBUFFER_TOKEN,
            ..Default::default()
        }];
        let mut answer = describe(&mut output);
        let mut attributes = 0u32;
        let mut made = SecHandle::default();
        // SAFETY: every pointer is to a local or to `self.coded`, which outlive the call; the
        // first call has no context and no input and gets a new one, later ones update theirs.
        let state = unsafe {
            sspi::InitializeSecurityContextW(
                Some(&self.context.credentials.0),
                old.as_ref().map(std::ptr::from_ref),
                None,
                WANTED,
                0,
                0,
                old.is_some().then_some(std::ptr::from_ref(&input)),
                0,
                Some(&mut made),
                Some(&mut answer),
                &mut attributes,
                None,
            )
        };
        if state == SEC_E_INCOMPLETE_MESSAGE {
            return Ok(state);
        }
        if old.is_none() && state.is_ok() {
            self.context.handle = Some(made);
        }
        let token = &output[0];
        if !token.pvBuffer.is_null() {
            // SAFETY: Schannel allocated these bytes for us (ISC_REQ_ALLOCATE_MEMORY); they're
            // copied, then freed once.
            let bytes = unsafe {
                let b = std::slice::from_raw_parts(
                    token.pvBuffer.cast::<u8>(),
                    token.cbBuffer as usize,
                )
                .to_vec();
                let _ = sspi::FreeContextBuffer(token.pvBuffer);
                b
            };
            self.socket.write_all(&bytes)?;
        }
        if state != SEC_E_OK && state != SEC_I_CONTINUE_NEEDED {
            return Err(failed("TLS handshake", &state.into()));
        }
        // SAFETY: `input` still describes the two buffers above.
        let extra = unsafe { &*input.pBuffers.add(1) };
        let left = if extra.BufferType == sspi::SECBUFFER_EXTRA {
            extra.cbBuffer as usize
        } else {
            0
        };
        let used = self.coded.len().saturating_sub(left);
        self.coded.drain(..used);
        Ok(state)
    }

    /// The server's certificate, by its SHA-256.
    fn print(&self) -> io::Result<Print> {
        let handle = self.context.handle.as_ref().ok_or(io::ErrorKind::Other)?;
        let mut certificate: *mut crypt::CERT_CONTEXT = std::ptr::null_mut();
        // SAFETY: the context is made, and this attribute fills in a certificate's pointer.
        unsafe {
            sspi::QueryContextAttributesW(
                handle,
                sspi::SECPKG_ATTR_REMOTE_CERT_CONTEXT,
                (&raw mut certificate).cast::<c_void>(),
            )
        }
        .map_err(|e| failed("the certificate", &e))?;
        if certificate.is_null() {
            return Err(io::Error::other("no certificate"));
        }
        // SAFETY: a valid certificate that's ours to free, once, after its bytes were read.
        Ok(unsafe {
            let c = &*certificate;
            let der = std::slice::from_raw_parts(c.pbCertEncoded, c.cbCertEncoded as usize);
            let print = Print::of(der);
            let _ = crypt::CertFreeCertificateContext(Some(certificate));
            print
        })
    }

    /// Decrypts one message out of what came; whether there was a whole one.
    fn decrypt(&mut self) -> io::Result<bool> {
        if self.coded.is_empty() {
            return Ok(false);
        }
        let handle = self.context.handle.as_ref().ok_or(io::ErrorKind::Other)?;
        let start = self.coded.as_ptr() as usize;
        let mut buffers = [
            buffer(sspi::SECBUFFER_DATA, &mut self.coded),
            sspi::SecBuffer::default(),
            sspi::SecBuffer::default(),
            sspi::SecBuffer::default(),
        ];
        let message = describe(&mut buffers);
        // SAFETY: decrypts inside `self.coded`, which nothing else touches meanwhile.
        let state = unsafe { sspi::DecryptMessage(handle, &message, 0, None) };
        if state == SEC_E_INCOMPLETE_MESSAGE {
            return Ok(false);
        }
        if state == SEC_I_CONTEXT_EXPIRED {
            self.ended = true;
            return Ok(true);
        }
        // Renegotiating is refused with the rest: Seraphim never asks for it.
        if state != SEC_E_OK {
            return Err(failed("TLS", &state.into()));
        }
        let mut left = 0;
        for b in &buffers {
            if b.BufferType == sspi::SECBUFFER_DATA && b.cbBuffer > 0 {
                let at = (b.pvBuffer as usize).saturating_sub(start);
                let part = self.coded.get(at..at + b.cbBuffer as usize);
                self.clear
                    .extend_from_slice(part.ok_or(io::ErrorKind::InvalidData)?);
            } else if b.BufferType == sspi::SECBUFFER_EXTRA {
                left = b.cbBuffer as usize;
            }
        }
        self.coded.drain(..self.coded.len().saturating_sub(left));
        Ok(true)
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.taken == self.clear.len() {
            self.clear.clear();
            self.taken = 0;
            if self.ended || buf.is_empty() {
                return Ok(0);
            }
            // The socket ending without TLS' own goodbye reads as the end: every answer says
            // how long it is, so none can be taken for whole when it isn't.
            if !self.decrypt()? && !self.receive()? {
                return Ok(0);
            }
        }
        let n = buf.len().min(self.clear.len() - self.taken);
        buf[..n].copy_from_slice(&self.clear[self.taken..self.taken + n]);
        self.taken += n;
        Ok(n)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let part = &buf[..buf.len().min(self.sizes.cbMaximumMessage as usize)];
        if part.is_empty() {
            return Ok(0);
        }
        let handle = self.context.handle.as_ref().ok_or(io::ErrorKind::Other)?;
        let head = self.sizes.cbHeader as usize;
        let mut message = vec![0u8; head + part.len() + self.sizes.cbTrailer as usize];
        message[head..head + part.len()].copy_from_slice(part);
        let sent = {
            let (header, rest) = message.split_at_mut(head);
            let (data, trailer) = rest.split_at_mut(part.len());
            let mut buffers = [
                buffer(sspi::SECBUFFER_STREAM_HEADER, header),
                buffer(sspi::SECBUFFER_DATA, data),
                buffer(sspi::SECBUFFER_STREAM_TRAILER, trailer),
                sspi::SecBuffer::default(),
            ];
            let whole = describe(&mut buffers);
            // SAFETY: encrypts inside `message`, laid out as the context's sizes ask.
            unsafe { sspi::EncryptMessage(handle, 0, &whole, 0) }
                .ok()
                .map_err(|e| failed("TLS", &e))?;
            buffers[..3]
                .iter()
                .map(|b| b.cbBuffer as usize)
                .sum::<usize>()
        };
        self.socket.write_all(&message[..sent])?;
        Ok(part.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

/// Locks `secret`, so that only this Windows user can read it again.
///
/// # Errors
/// Windows can't.
pub fn lock(secret: &[u8]) -> io::Result<Vec<u8>> {
    data(secret, true)
}

/// What was locked.
///
/// # Errors
/// Another user locked it, or it was changed.
pub fn unlock(locked: &[u8]) -> io::Result<Vec<u8>> {
    data(locked, false)
}

fn data(bytes: &[u8], locks: bool) -> io::Result<Vec<u8>> {
    let given = crypt::CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut made = crypt::CRYPT_INTEGER_BLOB::default();
    let flags = crypt::CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: `given` is only read and outlives the call, which fills in `made`.
    let done = unsafe {
        if locks {
            crypt::CryptProtectData(&given, PCWSTR::null(), None, None, None, flags, &mut made)
        } else {
            crypt::CryptUnprotectData(&given, None, None, None, None, flags, &mut made)
        }
    };
    done.map_err(|e| failed("locking", &e))?;
    if made.pbData.is_null() {
        return Err(io::Error::other("locking gave nothing"));
    }
    // SAFETY: Windows allocated these bytes for us; they're copied, then freed once.
    Ok(unsafe {
        let out = std::slice::from_raw_parts(made.pbData, made.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(made.pbData.cast())));
        out
    })
}
