//! The updater's network requests, the only ones Ophanim makes to the internet.
//!
//! The check: `GET https://api.github.com/repos/{repo}/releases`. The download, only when
//! asked for: the release zip from its github.com URL (GitHub sends it on to its download
//! host), then GitHub's attestations for it. All through WinHTTP (Windows' own HTTP stack,
//! system proxy settings, TLS by Windows). No cookies, no identifiers: only the user agent
//! "Ophanim/<version>" that GitHub's API requires.

use ophanim_core::update::Fetch;
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{HSTRING, PCWSTR};

/// GitHub's API.
const API: &str = "api.github.com";
/// Headers GitHub's API asks for.
const API_HEADERS: &str =
    "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n";
/// The most an API answer may be.
const API_MAX: usize = 4 << 20;
/// The most a release zip may be.
const ZIP_MAX: usize = 256 << 20;

/// One of the updater's requests: the body, or why not. `progress` gets the bytes so far
/// and the total (0 while unknown).
///
/// # Errors
/// There's no connection, or GitHub's answer isn't one.
pub fn fetch(what: &Fetch, progress: &dyn Fn(u64, u64)) -> Result<Vec<u8>, String> {
    let (host, path, headers, max) = match what {
        Fetch::Zip(url) => {
            let (host, path) =
                ophanim_core::update::split_https(url).ok_or("not an https address")?;
            // Only from GitHub; it sends the file on from its download host.
            if host != "github.com" {
                return Err(format!("not a GitHub download ({host})"));
            }
            (host, path, "Accept: application/octet-stream\r\n", ZIP_MAX)
        }
        Fetch::Releases(path) | Fetch::Attestations(path) => {
            (API, path.as_str(), API_HEADERS, API_MAX)
        }
    };
    match get(host, path, headers, max, progress)? {
        (200, body) => Ok(body),
        // None for this file, which is an answer.
        (404, _) if matches!(what, Fetch::Attestations(_)) => {
            Ok(br#"{"attestations":[]}"#.to_vec())
        }
        (status, _) => Err(format!("HTTP {status}")),
    }
}

/// One HTTPS GET: (status, body). Redirects are followed (WinHTTP's default, never from
/// HTTPS to HTTP); a body over `max` bytes is refused. `progress` gets the bytes so far
/// and the total (0 while unknown).
fn get(
    host: &str,
    path: &str,
    headers: &str,
    max: usize,
    progress: &dyn Fn(u64, u64),
) -> Result<(u32, Vec<u8>), String> {
    let agent = HSTRING::from(format!("Ophanim/{}", ophanim_core::VERSION));
    let host = HSTRING::from(host);
    let path = HSTRING::from(path);
    // SAFETY: WinHTTP handles are closed in reverse order before returning; buffers are
    // sized as passed.
    unsafe {
        let session = WinHttpOpen(
            &agent,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let _ = WinHttpSetTimeouts(session, 10_000, 10_000, 15_000, 30_000);
        let connect = WinHttpConnect(session, &host, INTERNET_DEFAULT_HTTPS_PORT, 0);
        let request = if connect.is_null() {
            std::ptr::null_mut()
        } else {
            WinHttpOpenRequest(
                connect,
                &HSTRING::from("GET"),
                &path,
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        };
        let result = if request.is_null() {
            Err("couldn't open the request".to_owned())
        } else {
            exchange(request, headers, max, progress)
        };
        if !request.is_null() {
            let _ = WinHttpCloseHandle(request);
        }
        if !connect.is_null() {
            let _ = WinHttpCloseHandle(connect);
        }
        let _ = WinHttpCloseHandle(session);
        result
    }
}

/// A number from the answer's headers.
///
/// # Safety
/// `request` is an open WinHTTP request handle with its answer received.
unsafe fn header_number(request: *mut core::ffi::c_void, which: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut len = size_of::<u32>() as u32;
    // SAFETY: guaranteed by the caller; the buffer is a u32, as passed.
    unsafe {
        WinHttpQueryHeaders(
            request,
            which | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut value).cast()),
            &mut len,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    Some(value)
}

/// Sends the request and reads the answer.
///
/// # Safety
/// `request` is an open WinHTTP request handle.
unsafe fn exchange(
    request: *mut core::ffi::c_void,
    headers: &str,
    max: usize,
    progress: &dyn Fn(u64, u64),
) -> Result<(u32, Vec<u8>), String> {
    let headers: Vec<u16> = headers.encode_utf16().collect();
    // SAFETY: guaranteed by the caller; buffers are sized as passed.
    unsafe {
        WinHttpSendRequest(request, Some(&headers), None, 0, 0, 0).map_err(|e| e.to_string())?;
        WinHttpReceiveResponse(request, std::ptr::null_mut()).map_err(|e| e.to_string())?;
        let status =
            header_number(request, WINHTTP_QUERY_STATUS_CODE).ok_or("no status in the answer")?;
        let total = header_number(request, WINHTTP_QUERY_CONTENT_LENGTH).unwrap_or(0);
        if total as usize > max {
            return Err("answer too large".into());
        }
        let mut body = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request, &mut available).map_err(|e| e.to_string())?;
            if available == 0 {
                break;
            }
            if body.len() + available as usize > max {
                return Err("answer too large".into());
            }
            let start = body.len();
            body.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(
                request,
                body[start..].as_mut_ptr().cast(),
                available,
                &mut read,
            )
            .map_err(|e| e.to_string())?;
            body.truncate(start + read as usize);
            progress(body.len() as u64, u64::from(total));
        }
        Ok((status, body))
    }
}
