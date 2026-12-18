//! A GET through Windows' own WinHTTP: its certificates, its proxy settings, its redirects.

use std::{
	ffi::c_void,
	ptr::{null, null_mut}
};

use windows_sys::Win32::{Foundation::GetLastError, Networking::WinHttp::*};

struct Handle(*mut c_void);

impl Drop for Handle {
	fn drop(&mut self) {
		unsafe { WinHttpCloseHandle(self.0) };
	}
}

fn wide(s: &str) -> Vec<u16> {
	s.encode_utf16().chain([0]).collect()
}

fn lost() -> String {
	format!("No connection (error {})", unsafe { GetLastError() })
}

fn open(h: *mut c_void) -> Result<Handle, String> {
	if h.is_null() {
		Err(lost())
	} else {
		Ok(Handle(h))
	}
}

fn check(ok: i32) -> Result<(), String> {
	if ok == 0 {
		Err(lost())
	} else {
		Ok(())
	}
}

/// `range`: the first byte and how many. `tell` hears how much has come, and stops it
/// by returning false. At most `limit` bytes. Only https, or (for testing) this machine.
pub fn get(
	url: &str,
	range: Option<(u64, u64)>,
	limit: u64,
	tell: &dyn Fn(u64) -> bool
) -> Result<Vec<u8>, String> {
	let (secure, rest) = match (url.strip_prefix("https://"), url.strip_prefix("http://")) {
		(Some(r), _) => (true, r),
		(_, Some(r)) if r.starts_with("127.0.0.1:") => (false, r),
		_ => return Err("Bad address".into())
	};
	let (host, path) = rest.split_once('/').ok_or("Bad address")?;
	let (host, port) = match host.split_once(':') {
		Some((h, p)) => (h, p.parse().map_err(|_| "Bad address")?),
		None => (host, 443)
	};
	unsafe {
		let access = if secure {
			WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
		} else {
			WINHTTP_ACCESS_TYPE_NO_PROXY
		};
		let session = open(WinHttpOpen(wide("Launcher/1").as_ptr(), access, null(), null(), 0))?;
		check(WinHttpSetTimeouts(session.0, 5_000, 6_000, 15_000, 20_000))?;
		let conn = open(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
		let flags = if secure { WINHTTP_FLAG_SECURE } else { 0 } | WINHTTP_FLAG_REFRESH;
		let req = open(WinHttpOpenRequest(
			conn.0,
			wide("GET").as_ptr(),
			wide(&format!("/{path}")).as_ptr(),
			null(),
			null(),
			null(),
			flags
		))?;
		let head = range.map(|(a, n)| wide(&format!("Range: bytes={a}-{}", a + n - 1)));
		let (hp, hn) = head
			.as_ref()
			.map_or((null(), 0), |h| (h.as_ptr(), h.len() as u32 - 1));
		check(WinHttpSendRequest(req.0, hp, hn, null(), 0, 0, 0))?;
		check(WinHttpReceiveResponse(req.0, null_mut()))?;
		let (mut status, mut size) = (0u32, 4u32);
		check(WinHttpQueryHeaders(
			req.0,
			WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
			null(),
			(&raw mut status).cast(),
			&mut size,
			null_mut()
		))?;
		if status != if range.is_some() { 206 } else { 200 } {
			return Err(format!("The server said {status}"));
		}
		let mut out = Vec::new();
		let mut buf = vec![0u8; 64 << 10];
		loop {
			let mut n = 0u32;
			check(WinHttpReadData(
				req.0,
				buf.as_mut_ptr().cast(),
				buf.len() as u32,
				&mut n
			))?;
			if n == 0 {
				return Ok(out);
			}
			out.extend_from_slice(&buf[..n as usize]);
			if out.len() as u64 > limit {
				return Err("More than was asked for".into());
			}
			if !tell(out.len() as u64) {
				return Err("Stopped".into());
			}
		}
	}
}
