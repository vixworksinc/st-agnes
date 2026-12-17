//! Echograms to reverb parameters, and the DSP that plays them. Pure code.
//!
//! The first half follows the vaudio recipe: an echogram (energy against time, per
//! band) is turned into decay times from a Schroeder backward integration, an
//! early-reflection delay, a late-reverb delay, gains, a high cut, density and
//! diffusion. The second half is a small Schroeder reverb (damped combs and two
//! allpasses), a one-pole low-pass, an extra delay line and a feedback echo, all
//! driven by those parameters through atomics so a rodio source on the audio thread
//! and the game thread never lock each other.

use std::sync::atomic::{AtomicU32, Ordering};

use super::materials::{RoomTag, HF, LF};

// ---------------------------------------------------------------------------
// Echogram and the parameters derived from it
// ---------------------------------------------------------------------------

/// Echogram resolution: 10 ms bins over 5.12 s (a long hall can ring that long).
pub const BIN_MS: f32 = 10.0;
pub const BINS: usize = 512;

pub const DECAY_MIN: f32 = 0.1;
pub const DECAY_MAX: f32 = 12.0;

/// Energy against time for the two bands, summed over every traced ray, plus the
/// bookkeeping the formulas need.
#[derive(Clone, Debug)]
pub struct Echogram {
	pub lf:             Vec<f32>,
	pub hf:             Vec<f32>,
	pub rays:           u32,
	/// How many bounces a ray could have made.
	pub depth:          u32,
	/// Energy that left the world (summed over rays, as a fraction of one ray's start).
	pub outside:        f32,
	/// Mean scatter coefficient of the surfaces hit.
	pub roughness:      f32,
	/// Mean seconds between bounces.
	pub gap_s:          f32,
	/// Mean metres between bounces.
	pub mean_free_path: f32
}

impl Echogram {
	pub fn new() -> Self {
		Echogram {
			lf:             vec![0.0; BINS],
			hf:             vec![0.0; BINS],
			rays:           0,
			depth:          1,
			outside:        0.0,
			roughness:      0.0,
			gap_s:          0.05,
			mean_free_path: 5.0
		}
	}
	pub fn total(
		&self,
		band: usize
	) -> f32 {
		if band == LF { &self.lf } else { &self.hf }.iter().sum()
	}
	fn avg(&self) -> Vec<f32> {
		self.lf.iter().zip(&self.hf).map(|(a, b)| (a + b) * 0.5).collect()
	}
}

impl Default for Echogram {
	fn default() -> Self {
		Self::new()
	}
}

/// What a room does to sound, in the units the DSP wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbParams {
	/// Seconds for the low band to fall 60 dB.
	pub decay_lf:          f32,
	pub decay_hf:          f32,
	/// Seconds before the first reflection, and before the late tail.
	pub reflections_delay: f32,
	pub late_delay:        f32,
	/// Amplitude of the loudest of early and late energy, 0..1.
	pub wet:               f32,
	/// 0 only early reflections .. 1 only late reverb.
	pub early_late_mix:    f32,
	pub diffusion:         f32,
	pub density:           f32,
	/// Cut-off that matches how much quieter the room's highs are than its lows.
	pub high_cut_hz:       f32,
	/// Share of energy that escaped the world (0 indoors, 1 open air).
	pub outside:           f32,
	/// Share of the possible returned energy that came back.
	pub returned:          f32,
	/// Distinct repeating echo: delay seconds and level (0 = none).
	pub echo_delay:        f32,
	pub echo_gain:         f32,
	/// Mean free path, metres: the room's size.
	pub room_size:         f32
}

impl ReverbParams {
	/// No room at all: dry.
	pub const DRY: ReverbParams = ReverbParams {
		decay_lf:          DECAY_MIN,
		decay_hf:          DECAY_MIN,
		reflections_delay: 0.0,
		late_delay:        0.0,
		wet:               0.0,
		early_late_mix:    0.5,
		diffusion:         0.5,
		density:           0.5,
		high_cut_hz:       20000.0,
		outside:           1.0,
		returned:          0.0,
		echo_delay:        0.0,
		echo_gain:         0.0,
		room_size:         1.0
	};

	pub fn decay(&self) -> f32 {
		(self.decay_lf + self.decay_hf) * 0.5
	}

	pub fn lerp(
		&self,
		o: &ReverbParams,
		t: f32
	) -> ReverbParams {
		let l = |a: f32, b: f32| a + (b - a) * t;
		ReverbParams {
			decay_lf:          l(self.decay_lf, o.decay_lf),
			decay_hf:          l(self.decay_hf, o.decay_hf),
			reflections_delay: l(self.reflections_delay, o.reflections_delay),
			late_delay:        l(self.late_delay, o.late_delay),
			wet:               l(self.wet, o.wet),
			early_late_mix:    l(self.early_late_mix, o.early_late_mix),
			diffusion:         l(self.diffusion, o.diffusion),
			density:           l(self.density, o.density),
			high_cut_hz:       l(self.high_cut_hz, o.high_cut_hz),
			outside:           l(self.outside, o.outside),
			returned:          l(self.returned, o.returned),
			echo_delay:        l(self.echo_delay, o.echo_delay),
			echo_gain:         l(self.echo_gain, o.echo_gain),
			room_size:         l(self.room_size, o.room_size)
		}
	}

	/// Lean the room toward what its name says (see [`RoomTag`]).
	pub fn tagged(
		mut self,
		tag: RoomTag
	) -> ReverbParams {
		let (mul, lo, hi, echo) = tag.bias();
		self.decay_lf = (self.decay_lf * mul).clamp(lo, hi.max(lo)).clamp(DECAY_MIN, DECAY_MAX);
		self.decay_hf = (self.decay_hf * mul)
			.clamp(lo * 0.6, hi.max(lo))
			.clamp(DECAY_MIN, DECAY_MAX);
		if tag != RoomTag::None && tag != RoomTag::Dry {
			self.wet = self.wet.max(0.45);
			self.outside = self.outside.min(0.3);
		}
		if tag == RoomTag::Dry {
			self.wet *= 0.4;
		}
		if echo && self.echo_gain < 0.18 {
			self.echo_delay = (self.room_size * 2.0 / 343.0).clamp(0.09, 0.25);
			self.echo_gain = 0.22;
		}
		self
	}

	pub fn sane(&self) -> bool {
		[
			self.decay_lf,
			self.decay_hf,
			self.reflections_delay,
			self.late_delay,
			self.wet,
			self.early_late_mix,
			self.diffusion,
			self.density,
			self.high_cut_hz,
			self.outside,
			self.returned,
			self.echo_delay,
			self.echo_gain,
			self.room_size
		]
		.iter()
		.all(|v| v.is_finite())
	}
}

/// Seconds to fall 60 dB, from a Schroeder backward integration of the echogram:
/// time between the -5 dB and -25 dB points x 3 (T20), else -35 dB x 2 (T30), else
/// the slope so far if it fell at least 8 dB. 0 when there is nothing to measure.
pub fn rt60(echo: &[f32]) -> f32 {
	let total: f32 = echo.iter().sum();
	if total <= 0.0 {
		return 0.0;
	}
	// Backward integration, in dB relative to the whole.
	let mut acc = 0.0f32;
	let mut db = vec![f32::NEG_INFINITY; echo.len()];
	for i in (0..echo.len()).rev() {
		acc += echo[i];
		db[i] = 10.0 * (acc / total).max(1e-12).log10();
	}
	let cross = |level: f32| -> Option<f32> {
		for i in 0..echo.len() - 1 {
			if db[i + 1] < level {
				let span = db[i] - db[i + 1];
				let f = if span > 1e-9 { (db[i] - level) / span } else { 0.0 };
				return Some((i as f32 + f) * BIN_MS / 1000.0);
			}
		}
		None
	};
	let Some(t5) = cross(-5.0) else { return 0.0 };
	let min_span = 3.0 * BIN_MS / 1000.0;
	if let Some(t) = cross(-25.0) {
		if t - t5 >= min_span {
			return (t - t5) * 3.0;
		}
	}
	if let Some(t) = cross(-35.0) {
		if t - t5 >= min_span {
			return (t - t5) * 2.0;
		}
	}
	// Never fell far enough in the window: extrapolate the slope there is.
	let end = db.iter().rposition(|d| d.is_finite() && *d > -90.0).unwrap_or(0);
	let drop = -5.0 - db[end];
	let dt = end as f32 * BIN_MS / 1000.0 - t5;
	if drop >= 8.0 && dt > 0.0 {
		return dt * 55.0 / drop;
	}
	0.0
}

/// Turn an echogram into reverb parameters.
pub fn derive(e: &Echogram) -> ReverbParams {
	let rays = e.rays.max(1) as f32;
	let depth = e.depth.max(1) as f32;
	let (tl, th) = (e.total(LF), e.total(HF));
	let total = tl + th;
	if total <= 0.0 {
		return ReverbParams::DRY;
	}
	let returned = ((total * 0.5) / (rays * depth)).clamp(0.0, 1.0);
	let outside = (e.outside / rays).clamp(0.0, 1.0);
	let avg = e.avg();
	let max_e = avg.iter().cloned().fold(0.0, f32::max);

	let decay = |v: f32| {
		if v <= 0.0 {
			DECAY_MIN
		} else {
			v.clamp(DECAY_MIN, DECAY_MAX)
		}
	};
	let (decay_lf, decay_hf) = (decay(rt60(&e.lf)), decay(rt60(&e.hf)));

	// Reflections delay: the first bin with at least 1 % of the peak.
	let first = avg.iter().position(|v| *v >= max_e * 0.01).unwrap_or(0);
	let reflections_delay = (first as f32 * BIN_MS / 1000.0).clamp(0.0, 0.3);
	// Late delay: where a quarter of the energy has arrived, plus roughness.
	let mut acc = 0.0;
	let mut q = 0;
	for (i, v) in avg.iter().enumerate() {
		acc += v;
		if acc >= total * 0.25 {
			q = i;
			break;
		}
	}
	let late_delay = ((q as f32 * BIN_MS + e.roughness * 15.0) / 1000.0).clamp(0.0, 0.1);

	// Diffusion: how evenly the energy piles up until 90 % of it has arrived.
	let mut cum = 0.0;
	let mut knee = avg.len() - 1;
	for (i, v) in avg.iter().enumerate() {
		cum += v;
		if cum >= total * 0.45 {
			knee = i.max(2);
			break;
		}
	}
	let mut c = 0.0;
	let mut var = 0.0;
	for (j, v) in avg.iter().enumerate().take(knee + 1) {
		c += v;
		let ramp = total * 0.5 * (j as f32 / knee as f32);
		var += (c - ramp) * (c - ramp);
	}
	var /= (knee + 1) as f32 * (total * 0.5).powi(2);
	let diffusion = (1.0 - (var * 10.0).min(1.0) + e.roughness * 0.3 - outside * 0.25).clamp(0.0, 1.0);

	// Density: echo peaks per second in the first 150 ms, normalised.
	let n = (150.0 / BIN_MS) as usize;
	let mut peaks = 0;
	for i in 1..n.min(avg.len() - 1) {
		if avg[i] > max_e * 0.1 && avg[i] > avg[i - 1] && avg[i] > avg[i + 1] {
			peaks += 1;
		}
	}
	let density = (peaks as f32 / 0.15 / 60.0 + returned * 0.3 - outside * 0.3).clamp(0.0, 1.0);

	// High cut: a one-pole low-pass that is as far down at the high band as the
	// room's highs are under its lows.
	let r = (th / tl.max(1e-9)).sqrt();
	let high_cut_hz = cutoff_for_ratio(r);

	// Early and late energy either side of an 80 ms transition.
	let split = (80.0 / BIN_MS) as usize;
	let sum = |v: &[f32], a: usize, b: usize| v[a.min(v.len())..b.min(v.len())].iter().sum::<f32>();
	let early = (sum(&e.lf, 0, split) + sum(&e.hf, 0, split)) * 0.5 / rays;
	let late = (sum(&e.lf, split, BINS) + sum(&e.hf, split, BINS)) * 0.5 / rays;
	let wet = (early.max(late) / depth).sqrt().clamp(0.0, 1.0);
	let (ea, la) = (early.sqrt(), late.sqrt());
	let early_late_mix = if ea + la > 0.0 { la / (ea + la) } else { 0.5 };

	// A distinct echo only in big, hard-edged, closed spaces.
	let (echo_delay, echo_gain) = if e.mean_free_path > 9.0 && decay_lf > 1.5 && outside < 0.3 && diffusion < 0.8 {
		(
			(e.mean_free_path * 2.0 / 343.0).clamp(0.075, 0.25),
			0.2 * (1.0 - outside)
		)
	} else {
		(0.0, 0.0)
	};

	ReverbParams {
		decay_lf,
		decay_hf,
		reflections_delay,
		late_delay,
		wet,
		early_late_mix,
		diffusion,
		density,
		high_cut_hz,
		outside,
		returned,
		echo_delay,
		echo_gain,
		room_size: e.mean_free_path
	}
}

/// The cut-off of a one-pole low-pass that leaves amplitude ratio `r` (0..1) of the
/// signal at the high band's reference frequency. 20 kHz (no filtering) when r ~ 1.
pub fn cutoff_for_ratio(r: f32) -> f32 {
	if !(r < 0.985) {
		return 20_000.0;
	}
	let r = r.max(0.01);
	(super::materials::HF_REF_HZ * r / (1.0 - r * r).sqrt()).clamp(150.0, 20_000.0)
}

// ---------------------------------------------------------------------------
// DSP
// ---------------------------------------------------------------------------

/// One-pole low-pass coefficient for `cutoff` Hz at sample rate `fs`.
pub fn lowpass_alpha(
	cutoff: f32,
	fs: f32
) -> f32 {
	if cutoff >= fs * 0.45 {
		return 1.0;
	}
	1.0 - (-std::f32::consts::TAU * cutoff.max(10.0) / fs).exp()
}

/// Comb feedback that makes a loop of `delay` samples fall 60 dB in `rt60` seconds.
pub fn comb_feedback(
	delay: usize,
	rt60: f32,
	fs: f32
) -> f32 {
	10f32.powf(-3.0 * delay as f32 / (rt60.max(0.05) * fs)).min(0.992)
}

/// The damping (0..1) a comb's loop low-pass needs so the loop gain at `hf_hz` is
/// `ratio` times its gain at DC.
pub fn damping_for_ratio(
	ratio: f32,
	hf_hz: f32,
	fs: f32
) -> f32 {
	if ratio >= 0.999 {
		return 0.0;
	}
	let w = (std::f32::consts::TAU * hf_hz / fs).min(3.0);
	let cw = w.cos();
	let mag = |d: f32| (1.0 - d) / (1.0 + d * d - 2.0 * d * cw).sqrt();
	let (mut lo, mut hi) = (0.0f32, 0.97f32);
	if mag(hi) > ratio {
		return hi;
	}
	for _ in 0..18 {
		let mid = 0.5 * (lo + hi);
		if mag(mid) > ratio {
			lo = mid;
		} else {
			hi = mid;
		}
	}
	0.5 * (lo + hi)
}

struct Comb {
	buf:  Vec<f32>,
	i:    usize,
	lp:   f32,
	g:    f32,
	damp: f32
}

impl Comb {
	fn new(n: usize) -> Self {
		Comb {
			buf:  vec![0.0; n.max(2)],
			i:    0,
			lp:   0.0,
			g:    0.0,
			damp: 0.0
		}
	}
	#[inline]
	fn tick(
		&mut self,
		x: f32
	) -> f32 {
		let y = self.buf[self.i];
		self.lp = y * (1.0 - self.damp) + self.lp * self.damp;
		self.buf[self.i] = x + self.lp * self.g;
		self.i += 1;
		if self.i == self.buf.len() {
			self.i = 0;
		}
		y
	}
}

struct Allpass {
	buf: Vec<f32>,
	i:   usize,
	g:   f32
}

impl Allpass {
	fn new(n: usize) -> Self {
		Allpass {
			buf: vec![0.0; n.max(2)],
			i:   0,
			g:   0.5
		}
	}
	#[inline]
	fn tick(
		&mut self,
		x: f32
	) -> f32 {
		let b = self.buf[self.i];
		let y = b - x;
		self.buf[self.i] = x + b * self.g;
		self.i += 1;
		if self.i == self.buf.len() {
			self.i = 0;
		}
		y
	}
}

/// A plain delay line.
struct Line {
	buf: Vec<f32>,
	i:   usize
}

impl Line {
	fn new(n: usize) -> Self {
		Line {
			buf: vec![0.0; n.max(2)],
			i:   0
		}
	}
	/// Push `x`, return what went in `n` samples ago.
	#[inline]
	fn tick(
		&mut self,
		x: f32,
		n: usize
	) -> f32 {
		let len = self.buf.len();
		let n = n.min(len - 1);
		let out = self.buf[(self.i + len - n) % len];
		self.buf[self.i] = x;
		self.i = (self.i + 1) % len;
		out
	}
}

/// Four damped combs and two allpasses (Schroeder/Freeverb layout), mono.
pub struct Reverb {
	fs:     f32,
	combs:  Vec<Comb>,
	passes: Vec<Allpass>,
	pre:    Line,
	pre_n:  usize
}

const COMB_MS: [f32; 4] = [29.7, 37.1, 41.1, 43.7];
const ALLPASS_MS: [f32; 2] = [5.0, 1.7];

impl Reverb {
	pub fn new(fs: f32) -> Self {
		let n = |ms: f32| (ms * 0.001 * fs) as usize;
		let mut r = Reverb {
			fs,
			combs: COMB_MS.iter().map(|m| Comb::new(n(*m))).collect(),
			passes: ALLPASS_MS.iter().map(|m| Allpass::new(n(*m))).collect(),
			pre: Line::new((0.2 * fs) as usize),
			pre_n: 0
		};
		r.set(1.0, 0.7, 0.5, 0.0);
		r
	}
	/// Decay of the low band, high-band-to-low decay ratio (0.1..1), diffusion (allpass
	/// gain 0.3..0.7) and pre-delay seconds.
	pub fn set(
		&mut self,
		rt_lf: f32,
		hf_ratio: f32,
		diffusion: f32,
		pre_s: f32
	) {
		let rt = rt_lf.clamp(DECAY_MIN, DECAY_MAX);
		let ratio = hf_ratio.clamp(0.1, 1.0);
		let hf_hz = (super::materials::HF_REF_HZ).min(self.fs * 0.3);
		for c in &mut self.combs {
			let n = c.buf.len();
			c.g = comb_feedback(n, rt, self.fs);
			let g_hf = comb_feedback(n, rt * ratio, self.fs);
			c.damp = damping_for_ratio((g_hf / c.g.max(1e-6)).min(1.0), hf_hz, self.fs);
		}
		for a in &mut self.passes {
			a.g = 0.3 + 0.4 * diffusion.clamp(0.0, 1.0);
		}
		self.pre_n = (pre_s.clamp(0.0, 0.19) * self.fs) as usize;
	}
	#[inline]
	pub fn tick(
		&mut self,
		x: f32
	) -> f32 {
		let x = self.pre.tick(x, self.pre_n) * 0.25;
		let mut t = 0.0;
		for c in &mut self.combs {
			t += c.tick(x);
		}
		for a in &mut self.passes {
			t = a.tick(t);
		}
		t
	}
}

/// Everything a sound's DSP chain reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxParams {
	/// Linear amplitude of the dry sound (volume, distance and occlusion included).
	pub gain:       f32,
	pub cutoff_hz:  f32,
	/// Extra delay from a longer path, seconds.
	pub delay_s:    f32,
	/// How much of the (post-gain) sound feeds the room.
	pub send:       f32,
	pub rt60:       f32,
	/// High band decay as a fraction of the low band's.
	pub rt60_hf:    f32,
	pub pre_s:      f32,
	pub diffusion:  f32,
	pub echo_delay: f32,
	pub echo_gain:  f32
}

impl Default for FxParams {
	fn default() -> Self {
		FxParams {
			gain:       1.0,
			cutoff_hz:  20_000.0,
			delay_s:    0.0,
			send:       0.0,
			rt60:       0.3,
			rt60_hf:    0.7,
			pre_s:      0.0,
			diffusion:  0.5,
			echo_delay: 0.0,
			echo_gain:  0.0
		}
	}
}

const N_FIELDS: usize = 10;

impl FxParams {
	fn to_array(self) -> [f32; N_FIELDS] {
		[
			self.gain,
			self.cutoff_hz,
			self.delay_s,
			self.send,
			self.rt60,
			self.rt60_hf,
			self.pre_s,
			self.diffusion,
			self.echo_delay,
			self.echo_gain
		]
	}
	fn from_array(a: [f32; N_FIELDS]) -> Self {
		FxParams {
			gain:       a[0],
			cutoff_hz:  a[1],
			delay_s:    a[2],
			send:       a[3],
			rt60:       a[4],
			rt60_hf:    a[5],
			pre_s:      a[6],
			diffusion:  a[7],
			echo_delay: a[8],
			echo_gain:  a[9]
		}
	}
}

/// [`FxParams`] shared between the game thread (writes) and the audio thread (reads).
pub struct SharedParams {
	v:      [AtomicU32; N_FIELDS],
	primed: AtomicU32,
	/// Seconds the tail may ring after the sound itself ends.
	tail:   AtomicU32
}

impl SharedParams {
	pub fn new(p: FxParams) -> Self {
		let a = p.to_array();
		SharedParams {
			v:      std::array::from_fn(|i| AtomicU32::new(a[i].to_bits())),
			primed: AtomicU32::new(0),
			tail:   AtomicU32::new(0f32.to_bits())
		}
	}
	pub fn store(
		&self,
		p: &FxParams
	) {
		for (i, x) in p.to_array().into_iter().enumerate() {
			self.v[i].store(x.to_bits(), Ordering::Relaxed);
		}
	}
	pub fn load(&self) -> FxParams {
		FxParams::from_array(std::array::from_fn(|i| {
			f32::from_bits(self.v[i].load(Ordering::Relaxed))
		}))
	}
	pub fn prime(&self) {
		self.primed.store(1, Ordering::Release);
	}
	pub fn is_primed(&self) -> bool {
		self.primed.load(Ordering::Acquire) != 0
	}
	pub fn set_tail(
		&self,
		s: f32
	) {
		self.tail.store(s.to_bits(), Ordering::Relaxed);
	}
	pub fn tail(&self) -> f32 {
		f32::from_bits(self.tail.load(Ordering::Relaxed))
	}
}

/// One channel of the chain: extra delay, low-pass, gain, then the room (reverb and
/// echo) fed from the post-gain signal. Parameters glide toward their targets.
pub struct ChannelFx {
	fs:        f32,
	cur:       FxParams,
	tgt:       FxParams,
	slew:      f32,
	lp:        f32,
	alpha:     f32,
	delay:     Line,
	delay_n:   f32,
	reverb:    Reverb,
	echo:      Line,
	echo_n:    usize,
	tick:      u32,
	/// Last output magnitude, for tail detection.
	pub level: f32
}

impl ChannelFx {
	pub fn new(
		fs: f32,
		start: FxParams
	) -> Self {
		let mut c = ChannelFx {
			fs,
			cur: start,
			tgt: start,
			slew: 1.0 - (-1.0 / (0.05 * fs)).exp(),
			lp: 0.0,
			alpha: 1.0,
			delay: Line::new((0.2 * fs) as usize),
			delay_n: 0.0,
			reverb: Reverb::new(fs),
			echo: Line::new((0.5 * fs) as usize),
			echo_n: 0,
			tick: 0,
			level: 0.0
		};
		c.refresh();
		c
	}
	pub fn set_target(
		&mut self,
		p: FxParams
	) {
		self.tgt = p;
	}
	/// Jump straight to the target (a sound's first block).
	pub fn snap(&mut self) {
		self.cur = self.tgt;
		self.delay_n = self.cur.delay_s * self.fs;
		self.refresh();
	}
	fn refresh(&mut self) {
		self.alpha = lowpass_alpha(self.cur.cutoff_hz, self.fs);
		self.reverb
			.set(self.cur.rt60, self.cur.rt60_hf, self.cur.diffusion, self.cur.pre_s);
		self.echo_n = (self.cur.echo_delay * self.fs).round() as usize;
	}
	#[inline]
	pub fn process(
		&mut self,
		x: f32
	) -> f32 {
		let (c, t, s) = (&mut self.cur, &self.tgt, self.slew);
		c.gain += (t.gain - c.gain) * s;
		c.send += (t.send - c.send) * s;
		c.echo_gain += (t.echo_gain - c.echo_gain) * s;
		c.cutoff_hz += (t.cutoff_hz - c.cutoff_hz) * s * 0.5;
		c.rt60 += (t.rt60 - c.rt60) * s * 0.1;
		c.rt60_hf += (t.rt60_hf - c.rt60_hf) * s * 0.1;
		c.pre_s += (t.pre_s - c.pre_s) * s * 0.1;
		c.diffusion += (t.diffusion - c.diffusion) * s * 0.1;
		c.echo_delay = t.echo_delay;
		self.tick = self.tick.wrapping_add(1);
		if self.tick % 64 == 0 {
			// Glide the extra delay by at most a sample a block (no zipper).
			let want = t.delay_s * self.fs;
			self.delay_n += (want - self.delay_n).clamp(-1.0, 1.0);
			self.refresh();
		}
		let d = self.delay.tick(x, self.delay_n as usize);
		self.lp += self.alpha * (d - self.lp);
		let dry = self.lp * self.cur.gain;
		let mut out = dry;
		if self.cur.send > 1e-4 {
			out += self.reverb.tick(dry * self.cur.send) * 1.6;
		}
		if self.cur.echo_gain > 1e-4 && self.echo_n > 0 {
			// A feedback echo: each repeat 45 % of the one before, a touch duller.
			let e = self.echo.tick(dry, self.echo_n);
			out += e * self.cur.echo_gain;
			let i = self.echo.i;
			let len = self.echo.buf.len();
			let back = (i + len - 1) % len;
			self.echo.buf[back] = dry + e * 0.45;
		}
		let out = out.clamp(-1.5, 1.5);
		self.level = self.level * 0.999 + out.abs() * 0.001;
		out
	}
}

/// Measure a reverb's RT60 offline: feed an impulse, integrate the response
/// backwards, fit T20 and scale. Returns seconds.
pub fn measure_rt60(
	rt: f32,
	hf_ratio: f32,
	fs: f32
) -> f32 {
	let mut r = Reverb::new(fs);
	r.set(rt, hf_ratio, 0.5, 0.0);
	let n = (fs * (rt * 1.6 + 1.0).min(20.0)) as usize;
	let mut sq = Vec::with_capacity(n);
	for i in 0..n {
		let y = r.tick(if i == 0 { 1.0 } else { 0.0 });
		sq.push(y * y);
	}
	// Bin to 10 ms and reuse the echogram estimator.
	let per = (fs * BIN_MS / 1000.0) as usize;
	let bins: Vec<f32> = sq.chunks(per).map(|c| c.iter().sum()).collect();
	rt60(&bins)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn lowpass_math() {
		assert_eq!(lowpass_alpha(30_000.0, 44_100.0), 1.0);
		let a = lowpass_alpha(1000.0, 44_100.0);
		assert!(a > 0.1 && a < 0.2, "{a}");
		assert!(lowpass_alpha(500.0, 44_100.0) < a);
		// The fitted cut-off really leaves ratio r at the reference frequency.
		for r in [0.1f32, 0.3, 0.6, 0.9] {
			let fc = cutoff_for_ratio(r);
			let h = 1.0 / (1.0 + (super::super::materials::HF_REF_HZ / fc).powi(2)).sqrt();
			assert!((h - r).abs() < 0.01, "r {r} fc {fc} h {h}");
		}
		assert_eq!(cutoff_for_ratio(1.0), 20_000.0);
	}

	#[test]
	fn comb_feedback_gives_the_rt60() {
		let fs = 44_100.0;
		let n = 1300;
		let g = comb_feedback(n, 2.0, fs);
		// After rt60 seconds, g^(rt60*fs/n) = 0.001
		let loops = 2.0 * fs / n as f32;
		assert!((g.powf(loops) - 0.001).abs() < 2e-4);
		assert!(damping_for_ratio(1.0, 4000.0, fs) == 0.0);
		let d = damping_for_ratio(0.5, 4000.0, fs);
		assert!(d > 0.0 && d < 0.97);
	}

	#[test]
	fn reverb_decays_and_never_blows_up() {
		for fs in [16_000.0f32, 44_100.0] {
			for (rt, hf) in [(0.2, 1.0), (1.0, 0.5), (4.0, 0.3), (12.0, 1.0)] {
				let mut r = Reverb::new(fs);
				r.set(rt, hf, 1.0, 0.05);
				let mut peak_late = 0.0f32;
				let mut peak_early = 0.0f32;
				for i in 0..(fs * (rt * 2.5 + 2.0)) as usize {
					let y = r.tick(if i == 0 { 1.0 } else { 0.0 });
					assert!(y.is_finite() && y.abs() < 4.0, "blew up at {i}: {y}");
					if i < (fs * 1.0) as usize {
						peak_early = peak_early.max(y.abs());
					}
					if i > (fs * (rt * 2.5 + 1.0)) as usize {
						peak_late = peak_late.max(y.abs());
					}
				}
				assert!(
					peak_late < peak_early * 0.1 + 1e-6,
					"rt {rt}: {peak_late} vs {peak_early}"
				);
			}
		}
		// Loud noise in forever stays bounded.
		let mut r = Reverb::new(16_000.0);
		r.set(12.0, 1.0, 1.0, 0.0);
		let mut s = 1u32;
		let mut worst = 0.0f32;
		for _ in 0..16_000 * 20 {
			s = s.wrapping_mul(1664525).wrapping_add(1013904223);
			let x = (s >> 9) as f32 / 8388608.0 - 1.0;
			worst = worst.max(r.tick(x).abs());
		}
		assert!(worst.is_finite() && worst < 400.0, "{worst}");
	}

	#[test]
	fn measured_rt60_follows_the_setting() {
		let short = measure_rt60(0.4, 0.7, 44_100.0);
		let long = measure_rt60(3.0, 0.7, 44_100.0);
		assert!(short > 0.15 && short < 0.9, "{short}");
		assert!(long > 1.8 && long < 5.0, "{long}");
		assert!(long > short * 3.0);
	}

	#[test]
	fn echo_delay_is_in_samples() {
		let fs = 16_000.0;
		let p = FxParams {
			echo_delay: 0.2,
			echo_gain: 0.5,
			..Default::default()
		};
		let mut fx = ChannelFx::new(fs, p);
		fx.snap();
		let mut ys = Vec::new();
		for i in 0..8000 {
			ys.push(fx.process(if i == 0 { 1.0 } else { 0.0 }));
		}
		let want = (0.2 * fs).round() as usize;
		let at = (100..ys.len())
			.max_by(|a, b| ys[*a].abs().total_cmp(&ys[*b].abs()))
			.unwrap();
		assert!(at.abs_diff(want) <= 1, "echo at {at}, wanted {want}");
		// The echo repeats, quieter.
		let mut fx2 = ChannelFx::new(fs, p);
		fx2.snap();
		let y: Vec<f32> = (0..9000).map(|i| fx2.process(if i == 0 { 1.0 } else { 0.0 })).collect();
		assert!(y[want * 2].abs() < y[want].abs() && y[want * 2].abs() > 0.0);
	}

	#[test]
	fn rt60_of_a_known_decay() {
		// Energy falling 60 dB per 1.2 s.
		let echo: Vec<f32> = (0..BINS).map(|i| 10f32.powf(-6.0 * (i as f32 * 0.01) / 1.2)).collect();
		let t = rt60(&echo);
		assert!((t - 1.2).abs() < 0.12, "{t}");
		assert_eq!(rt60(&vec![0.0; BINS]), 0.0);
	}

	#[test]
	fn shared_params_round_trip() {
		let p = FxParams {
			gain: 0.3,
			cutoff_hz: 900.0,
			send: 0.2,
			..Default::default()
		};
		let s = SharedParams::new(FxParams::default());
		s.store(&p);
		assert_eq!(s.load(), p);
		assert!(!s.is_primed());
		s.prime();
		assert!(s.is_primed());
	}
}
