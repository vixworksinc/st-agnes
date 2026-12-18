//! "St. Agnes.exe": looks for an update, brings game\ up to date, starts the game. With no
//! connection (or if anything goes wrong) it starts the version that's there.

#![windows_subsystem = "windows"]

use std::{
	path::PathBuf,
	ptr::{null, null_mut},
	sync::{
		atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed},
		Mutex
	},
	time::{Duration, Instant}
};

use update::{http, Manifest, Place, Progress, LIST, PACK};
use windows_sys::Win32::{
	Foundation::*,
	Graphics::Gdi::*,
	System::LibraryLoader::GetModuleHandleW,
	UI::{HiDpi::*, WindowsAndMessaging::*}
};

const RELEASES: &str = "https://github.com/vixworksinc/st-agnes/releases";
const GAME_EXE: &str = "St. Agnes.exe";

/// What the window says.
struct Show {
	line:  String,
	small: String,
	/// 0..1, or none yet.
	bar:   Option<f32>,
	/// "Play without updating" is on offer.
	skip:  bool
}

static SHOW: Mutex<Show> = Mutex::new(Show {
	line:  String::new(),
	small: String::new(),
	bar:   None,
	skip:  false
});
static SKIP: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn show(
	line: &str,
	small: String,
	bar: Option<f32>,
	skip: bool
) {
	*SHOW.lock().unwrap() = Show {
		line: line.into(),
		small,
		bar,
		skip
	};
}

/// Where the list is, and what goes either side of a release's name to find its pack.
fn addresses() -> (String, String, String) {
	// For testing: a folder of releases served by this very machine.
	if let Ok(u) = std::env::var("ST_AGNES_UPDATES") {
		if u.starts_with("http://127.0.0.1:") {
			return (format!("{u}/latest/{LIST}"), format!("{u}/"), format!("/{PACK}"));
		}
	}
	(
		format!("{RELEASES}/latest/download/{LIST}"),
		format!("{RELEASES}/download/"),
		format!("/{PACK}")
	)
}

/// Is the game open already? (Its exe can't be opened for writing while it runs.)
fn running(p: &Place) -> bool {
	std::fs::OpenOptions::new()
		.write(true)
		.open(p.game.join(GAME_EXE))
		.is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32))
}

fn bring_up_to_date(p: &Place) -> Result<(), String> {
	if running(p) {
		return Ok(());
	}
	p.finish()?;
	show("Looking for an update", String::new(), None, false);
	let (list, before, after) = addresses();
	let text = http::get(&list, None, 8 << 20, &|_| true)?;
	let new = String::from_utf8(text)
		.ok()
		.and_then(|t| Manifest::parse(&t))
		.ok_or("The update list is unreadable")?;
	let now = p.installed();
	// (A copy newer than the last release isn't taken back to it.)
	if now.as_ref().is_some_and(|m| m.build > new.build) {
		return Ok(());
	}
	let need = p.missing(&new);
	if need.is_empty() && now.as_ref() == Some(&new) {
		return Ok(());
	}
	let (line, skip) = if p.game.join(GAME_EXE).is_file() {
		("Updating", true)
	} else {
		("Downloading the game", false)
	};
	let began = Instant::now();
	show(line, String::new(), Some(0.0), skip);
	let fetch = |tag: &str, off: u64, len: u64, tell: &dyn Fn(u64)| {
		let url = format!("{before}{tag}{after}");
		let mut tries = 0;
		loop {
			let r = http::get(&url, Some((off, len)), len, &|n| {
				tell(n);
				!SKIP.load(Relaxed)
			});
			tries += 1;
			match r {
				Ok(b) if b.len() as u64 == len => return Ok(b),
				_ if SKIP.load(Relaxed) => return Err("Stopped".into()),
				_ if tries < 4 => std::thread::sleep(Duration::from_millis(400 << tries)),
				Ok(_) => return Err("The download was cut short".into()),
				Err(e) => return Err(e)
			}
		}
	};
	let tell = |g: Progress| {
		let mb = |b: u64| b as f64 / 1e6;
		let rate = mb(g.done) / began.elapsed().as_secs_f64().max(0.5);
		let small = format!("{:.1} of {:.1} MB    {rate:.1} MB/s", mb(g.done), mb(g.total));
		show(line, small, Some(g.done as f32 / g.total.max(1) as f32), skip);
	};
	p.update(&new, need, &fetch, &tell)
}

fn work(p: Place) {
	p.tidy();
	let r = bring_up_to_date(&p);
	let exe = p.game.join(GAME_EXE);
	if exe.is_file() {
		if let Err(e) = &r {
			let _ = std::fs::write(p.game.join("launcher.log"), format!("{e}\n"));
			// Not being able to look is nothing to bother anyone with; a failed update is.
			if SHOW.lock().unwrap().bar.is_some() && !SKIP.load(Relaxed) {
				show(
					"Couldn't update. Starting the version you have.",
					e.clone(),
					None,
					false
				);
				std::thread::sleep(Duration::from_secs(3));
			}
		}
		show("Starting", String::new(), None, false);
		let started = std::process::Command::new(&exe)
			.current_dir(&p.game)
			.args(std::env::args_os().skip(1))
			.spawn();
		match started {
			Ok(_) => std::thread::sleep(Duration::from_millis(900)),
			Err(e) => message(&format!("The game wouldn't start.\n\n{e}"))
		}
	} else {
		let why = r.err().unwrap_or_else(|| "The game isn't there".into());
		message(&format!(
			"The game couldn't be downloaded.\n\n{why}.\n\nCheck your connection and open this again. What already arrived is kept."
		));
	}
	unsafe { PostMessageW(WINDOW.load(Relaxed) as HWND, WM_APP, 0, 0) };
}

fn wide(s: &str) -> Vec<u16> {
	s.encode_utf16().chain([0]).collect()
}

fn message(s: &str) {
	let w = WINDOW.load(Relaxed) as HWND;
	unsafe {
		MessageBoxW(
			w,
			wide(s).as_ptr(),
			wide("St. Agnes").as_ptr(),
			MB_OK | MB_ICONWARNING
		)
	};
}

// ---- the window ----------------------------------------------------------------------

const W: i32 = 460;
const H: i32 = 210;

const fn rect(
	left: i32,
	top: i32,
	right: i32,
	bottom: i32
) -> RECT {
	RECT {
		left,
		top,
		right,
		bottom
	}
}

/// "Play without updating", in the bottom right corner.
const BUTTON: RECT = rect(256, 170, 436, 196);

const fn rgb(
	r: u32,
	g: u32,
	b: u32
) -> COLORREF {
	r | g << 8 | b << 16
}

unsafe fn text(
	dc: HDC,
	s: &str,
	mut r: RECT,
	(size, face): (i32, &str),
	colour: COLORREF,
	how: DRAW_TEXT_FORMAT
) {
	let f = CreateFontW(
		-size,
		0,
		0,
		0,
		400,
		0,
		0,
		0,
		DEFAULT_CHARSET as u32,
		OUT_DEFAULT_PRECIS as u32,
		CLIP_DEFAULT_PRECIS as u32,
		CLEARTYPE_QUALITY as u32,
		0,
		wide(face).as_ptr()
	);
	let was = SelectObject(dc, f);
	SetTextColor(dc, colour);
	let w = wide(s);
	DrawTextW(
		dc,
		w.as_ptr(),
		w.len() as i32 - 1,
		&mut r,
		how | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
	);
	SelectObject(dc, was);
	DeleteObject(f);
}

unsafe fn fill(
	dc: HDC,
	r: RECT,
	c: COLORREF
) {
	let b = CreateSolidBrush(c);
	FillRect(dc, &r, b);
	DeleteObject(b);
}

/// The window's size, and how much bigger than the design it is.
unsafe fn size(w: HWND) -> (RECT, f32) {
	let mut all = std::mem::zeroed();
	GetClientRect(w, &mut all);
	(all, all.right as f32 / W as f32)
}

unsafe fn paint(w: HWND) {
	let mut ps = std::mem::zeroed();
	let screen = BeginPaint(w, &mut ps);
	let (all, k) = size(w);
	let px = |v: i32| (v as f32 * k) as i32;
	let at = |r: RECT| rect(px(r.left), px(r.top), px(r.right), px(r.bottom));
	// Drawn aside and shown whole, so it doesn't flicker.
	let dc = CreateCompatibleDC(screen);
	let bmp = CreateCompatibleBitmap(screen, all.right, all.bottom);
	let was = SelectObject(dc, bmp);
	SetBkMode(dc, TRANSPARENT as i32);
	fill(dc, all, rgb(12, 12, 13));
	let s = SHOW.lock().unwrap();
	let (red, r) = (rgb(196, 30, 28), W - 24);
	text(dc, "ST. AGNES", at(rect(24, 16, r, 80)), (px(50), "Impact"), red, DT_LEFT);
	let body = |n: i32| (px(n), "Segoe UI");
	text(dc, &s.line, at(rect(24, 92, r, 118)), body(17), rgb(226, 222, 210), DT_LEFT);
	fill(dc, at(rect(24, 126, r, 132)), rgb(44, 42, 42));
	if let Some(b) = s.bar {
		let to = 24.0 + (W - 48) as f32 * b.clamp(0.0, 1.0);
		fill(dc, at(rect(24, 126, to as i32, 132)), red);
	}
	text(dc, &s.small, at(rect(24, 140, r, 162)), body(13), rgb(150, 146, 138), DT_LEFT);
	if s.skip {
		let how = DT_RIGHT | DT_VCENTER;
		text(dc, "Play without updating", at(BUTTON), body(13), rgb(190, 186, 176), how);
	}
	drop(s);
	BitBlt(screen, 0, 0, all.right, all.bottom, dc, 0, 0, SRCCOPY);
	SelectObject(dc, was);
	DeleteObject(bmp);
	DeleteDC(dc);
	EndPaint(w, &ps);
}

/// Is the mouse (client pixels) on the button?
unsafe fn on_button(
	w: HWND,
	x: i32,
	y: i32
) -> bool {
	let (_, k) = size(w);
	let (x, y) = ((x as f32 / k) as i32, (y as f32 / k) as i32);
	let b = BUTTON;
	SHOW.lock().unwrap().skip && (b.left..b.right).contains(&x) && (b.top..b.bottom).contains(&y)
}

unsafe extern "system" fn window(
	w: HWND,
	msg: u32,
	a: WPARAM,
	l: LPARAM
) -> LRESULT {
	match msg {
		WM_PAINT => paint(w),
		WM_TIMER => {
			InvalidateRect(w, null(), 0);
		}
		WM_LBUTTONUP => {
			if on_button(w, l as i16 as i32, (l >> 16) as i16 as i32) {
				SKIP.store(true, Relaxed);
			}
		}
		WM_MOUSEMOVE => {
			let hand = on_button(w, l as i16 as i32, (l >> 16) as i16 as i32);
			SetCursor(LoadCursorW(null_mut(), if hand { IDC_HAND } else { IDC_ARROW }));
		}
		WM_APP | WM_CLOSE => {
			DestroyWindow(w);
		}
		WM_DESTROY => PostQuitMessage(0),
		_ => return DefWindowProcW(w, msg, a, l)
	}
	0
}

fn main() {
	let me = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(GAME_EXE));
	let home = me.parent().map(PathBuf::from).unwrap_or_default();
	let p = Place {
		game: home.join("game"),
		me
	};
	unsafe {
		SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
		let k = GetDpiForSystem() as f32 / 96.0;
		let inst = GetModuleHandleW(null());
		let class = wide("StAgnesLauncher");
		let wc = WNDCLASSW {
			lpfnWndProc: Some(window),
			hInstance: inst,
			// (1: the icon build.rs puts in.)
			hIcon: LoadIconW(inst, 1 as _),
			lpszClassName: class.as_ptr(),
			..std::mem::zeroed()
		};
		RegisterClassW(&wc);
		let style = WS_POPUPWINDOW | WS_CAPTION | WS_MINIMIZEBOX;
		let mut r = rect(0, 0, (W as f32 * k) as i32, (H as f32 * k) as i32);
		AdjustWindowRect(&mut r, style, 0);
		let (w, h) = (r.right - r.left, r.bottom - r.top);
		let win = CreateWindowExW(
			0,
			class.as_ptr(),
			wide("St. Agnes").as_ptr(),
			style,
			(GetSystemMetrics(SM_CXSCREEN) - w) / 2,
			(GetSystemMetrics(SM_CYSCREEN) - h) / 2,
			w,
			h,
			null_mut(),
			null_mut(),
			inst,
			null()
		);
		WINDOW.store(win as isize, Relaxed);
		SetTimer(win, 1, 50, None);
		ShowWindow(win, SW_SHOWNORMAL);
		std::thread::spawn(move || work(p));
		let mut m = std::mem::zeroed();
		while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
			TranslateMessage(&m);
			DispatchMessageW(&m);
		}
	}
}
