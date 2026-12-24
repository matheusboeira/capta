use std::{
    ffi::c_void,
    io::{self, Read},
};

use windows::{
    Win32::Networking::WinHttp::{
        URL_COMPONENTS, WINHTTP_ACCESS_TYPE, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
        WINHTTP_INTERNET_SCHEME_HTTPS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
        WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest,
    },
    core::{HSTRING, PCWSTR, w},
};

use crate::application::ports::ReleaseFeed;

const MANIFEST_URL: &str = "https://github.com/matheusboeira/capta/releases/latest/download/latest.txt";
const USER_AGENT: PCWSTR = w!("capta");
const AUTOMATIC_PROXY: WINHTTP_ACCESS_TYPE = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
const STATUS_OK: u32 = 200;
const LARGEST_DOWNLOAD_BYTES: u64 = 64 * 1024 * 1024;
const WHOLE_FIELD: u32 = u32::MAX;

pub struct PublishedReleases;

impl ReleaseFeed for PublishedReleases {
    fn manifest(&self) -> Option<String> {
        String::from_utf8(get(MANIFEST_URL)?).ok()
    }

    fn download(&self, url: &str) -> Option<Vec<u8>> {
        get(url)
    }
}

struct Internet(*mut c_void);

impl Internet {
    fn open(handle: *mut c_void) -> Option<Internet> {
        (!handle.is_null()).then_some(Internet(handle))
    }
}

impl Drop for Internet {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

struct Address {
    host: HSTRING,
    port: u16,
    path: HSTRING,
}

pub struct Download {
    request: Internet,
    _connection: Internet,
    _session: Internet,
}

impl Download {
    pub fn open(url: &str) -> Option<Download> {
        let address = secure_address(url)?;
        let session = Internet::open(unsafe { WinHttpOpen(USER_AGENT, AUTOMATIC_PROXY, None, None, 0) })?;
        let connection = Internet::open(unsafe { WinHttpConnect(session.0, &address.host, address.port, 0) })?;
        let request = open_request(&connection, &address.path)?;
        unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) }.ok()?;
        unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.ok()?;

        (status_of(&request)? == STATUS_OK).then_some(Download { request, _connection: connection, _session: session })
    }
}

impl Read for Download {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut read = 0;
        let room = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        unsafe { WinHttpReadData(self.request.0, buffer.as_mut_ptr().cast(), room, &mut read) }?;

        Ok(read as usize)
    }
}

fn get(url: &str) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let read = Download::open(url)?.take(LARGEST_DOWNLOAD_BYTES + 1).read_to_end(&mut body).ok()?;

    (read as u64 <= LARGEST_DOWNLOAD_BYTES).then_some(body)
}

fn open_request(connection: &Internet, path: &HSTRING) -> Option<Internet> {
    let no_types = std::ptr::null();

    Internet::open(unsafe {
        WinHttpOpenRequest(connection.0, w!("GET"), path, None, None, no_types, WINHTTP_FLAG_SECURE)
    })
}

fn secure_address(url: &str) -> Option<Address> {
    let wide: Vec<u16> = url.encode_utf16().collect();

    let mut parts = URL_COMPONENTS {
        dwStructSize: size_of::<URL_COMPONENTS>() as u32,
        dwHostNameLength: WHOLE_FIELD,
        dwUrlPathLength: WHOLE_FIELD,
        ..Default::default()
    };

    unsafe { WinHttpCrackUrl(&wide, 0, &mut parts) }.ok()?;

    if parts.nScheme != WINHTTP_INTERNET_SCHEME_HTTPS {
        return None;
    }

    let host = unsafe { std::slice::from_raw_parts(parts.lpszHostName.0, parts.dwHostNameLength as usize) };
    let path = unsafe { std::slice::from_raw_parts(parts.lpszUrlPath.0, parts.dwUrlPathLength as usize) };

    Some(Address {
        host: HSTRING::from_wide(host),
        port: parts.nPort,
        path: HSTRING::from_wide(path),
    })
}

fn status_of(request: &Internet) -> Option<u32> {
    let mut status = 0_u32;
    let mut size = size_of::<u32>() as u32;
    let buffer = Some((&mut status as *mut u32).cast());
    let level = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
    unsafe { WinHttpQueryHeaders(request.0, level, PCWSTR::null(), buffer, &mut size, std::ptr::null_mut()) }.ok()?;

    Some(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https_addresses_are_fetched() {
        assert!(secure_address("http://example.com/capta.exe").is_none());
        assert!(secure_address("not a url").is_none());
    }

    #[test]
    fn an_https_address_splits_into_host_port_and_path() {
        let address = secure_address("https://example.com/releases/capta/latest.txt").unwrap();

        assert_eq!(address.host, "example.com");
        assert_eq!(address.port, 443);
        assert_eq!(address.path, "/releases/capta/latest.txt");
    }

    #[test]
    #[ignore]
    fn the_published_manifest_reads_as_a_release() {
        let manifest = PublishedReleases.manifest().unwrap();

        assert!(crate::domain::release::Release::parse(&manifest).is_some());
    }

    #[test]
    #[ignore]
    fn a_release_asset_is_downloaded_through_its_redirect() {
        let checksum = get(
            "https://github.com/BurntSushi/ripgrep/releases/download/14.1.1/ripgrep-14.1.1-x86_64-pc-windows-msvc.zip.sha256",
        );

        assert!(checksum.is_some_and(|bytes| bytes.len() > 64));
    }
}
