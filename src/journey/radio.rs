//! The van's radio: on whenever you're in it, off when you're not, and the same for everyone in
//! there with you. The mixing's `deck`.

use std::sync::{
	atomic::{AtomicBool, AtomicU32, Ordering},
	Arc, OnceLock
};

use bevy::{
	audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source, Volume},
	prelude::*
};

use super::{
	deck::{Mixer, Record, RATE, SONGS},
	Journey
};

/// The knobs, for the sound's own thread to look at.
#[derive(Default)]
struct Knobs {
	seed: AtomicU32,
	/// Tenths of a second it's been on; and where to jump to (that and one), if anywhere.
	at:   AtomicU32,
	jump: AtomicU32,
	play: AtomicBool,
	song: AtomicU32
}

static KNOBS: OnceLock<Arc<Knobs>> = OnceLock::new();
/// The songs, once they're unpacked.
static RECORDS: OnceLock<Vec<Record>> = OnceLock::new();

fn knobs() -> &'static Arc<Knobs> {
	KNOBS.get_or_init(Arc::default)
}

#[derive(Asset, TypePath)]
pub struct Radio;

pub struct Speaker {
	mixer: Mixer,
	seed:  u32,
	/// How far up it is: it comes on and goes off, it isn't chopped.
	up:    f32,
	count: u32,
	right: Option<f32>
}

impl Iterator for Speaker {
	type Item = f32;

	fn next(&mut self) -> Option<f32> {
		if let Some(r) = self.right.take() {
			return Some(r);
		}
		let k = knobs();
		if self.count == 0 {
			self.count = 480;
			let seed = k.seed.load(Ordering::Relaxed);
			if seed != self.seed {
				self.seed = seed;
				self.mixer = Mixer::new(seed);
			}
			let jump = k.jump.swap(0, Ordering::Relaxed);
			if jump > 0 {
				self.mixer.t = (jump - 1) as f64 * 0.1;
			}
			k.at.store((self.mixer.t * 10.0) as u32, Ordering::Relaxed);
			k.song.store(self.mixer.song() as u32, Ordering::Relaxed);
		}
		self.count -= 1;
		let want = k.play.load(Ordering::Relaxed) as u32 as f32;
		self.up += (want - self.up).clamp(-1.0, 1.0) * 1.0 / (0.12 * RATE as f32);
		let Some(records) = RECORDS.get().filter(|_| want > 0.0 || self.up > 0.002) else {
			self.right = Some(0.0);
			return Some(0.0);
		};
		let [l, r] = self.mixer.next(records);
		self.right = Some(r * self.up);
		Some(l * self.up)
	}
}

impl Source for Speaker {
	fn current_span_len(&self) -> Option<usize> {
		None
	}

	fn channels(&self) -> ChannelCount {
		ChannelCount::new(2).unwrap()
	}

	fn sample_rate(&self) -> SampleRate {
		SampleRate::new(RATE).unwrap()
	}

	fn total_duration(&self) -> Option<std::time::Duration> {
		None
	}
}

impl Decodable for Radio {
	type Decoder = Speaker;

	fn decoder(&self) -> Speaker {
		let k = knobs();
		let seed = k.seed.load(Ordering::Relaxed);
		// (The world's been built again: on from where it was.)
		let mut mixer = Mixer::new(seed);
		mixer.t = k.at.load(Ordering::Relaxed) as f64 * 0.1;
		Speaker { mixer, seed, up: 0.0, count: 0, right: None }
	}
}

#[derive(Component)]
pub struct Dial;

#[derive(Resource)]
pub struct Tuned {
	/// Switched on (R)?
	pub on: bool,
	/// A new story: a new order.
	fresh:  bool,
	song:   Option<u32>
}

impl Default for Tuned {
	fn default() -> Self {
		Tuned { on: true, fresh: true, song: None }
	}
}

pub fn plugin(app: &mut App) {
	app.add_audio_source::<Radio>().init_resource::<Tuned>();
}

/// Which order they're in and how far in it is, to tell the others.
pub fn tell() -> (u32, u32) {
	let k = knobs();
	(k.seed.load(Ordering::Relaxed), k.at.load(Ordering::Relaxed))
}

/// What the host's hearing: the same here.
pub fn told((seed, at): (u32, u32)) {
	let k = knobs();
	let other = k.seed.swap(seed, Ordering::Relaxed) != seed;
	if other || k.at.load(Ordering::Relaxed).abs_diff(at) > 8 {
		k.jump.store(at.saturating_add(1), Ordering::Relaxed);
	}
}

fn unpack() -> Vec<Record> {
	SONGS
		.iter()
		.map(|s| {
			let d = AudioSource { bytes: crate::audio::from_disk(s.file) }.decoder();
			let (rate, two) = (d.sample_rate().get(), d.channels().get() > 1);
			let all: Vec<i16> = d.map(|x| (x * 32_767.0) as i16).collect();
			let pcm = if two { all.chunks_exact(2).map(|c| [c[0], c[1]]).collect() } else { all.iter().map(|x| [*x; 2]).collect() };
			Record { rate, pcm }
		})
		.collect()
}

#[allow(clippy::too_many_arguments)]
pub fn play(
	mut commands: Commands,
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<crate::Controls>,
	title: Res<crate::title::Title>,
	settings: Res<crate::settings::Settings>,
	j: Res<Journey>,
	mut tuned: ResMut<Tuned>,
	mut state: ResMut<crate::interact::InteractState>,
	mut radios: ResMut<Assets<Radio>>,
	mut sinks: Query<Option<&mut AudioSink>, With<Dial>>,
	mut begun: Local<bool>
) {
	let k = knobs();
	if !super::on() {
		k.play.store(false, Ordering::Relaxed);
		return;
	}
	if !*begun {
		*begun = true;
		// (A second or so of unpacking, out of the way.)
		std::thread::spawn(|| RECORDS.get_or_init(unpack).len());
	}
	if title.on {
		tuned.fresh = true;
		tuned.song = None;
		k.play.store(false, Ordering::Relaxed);
		return;
	}
	if std::mem::take(&mut tuned.fresh) && !crate::net::is_client() {
		let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_millis() as u32);
		k.seed.store(now.wrapping_mul(2_654_435_761) ^ time.elapsed().subsec_nanos(), Ordering::Relaxed);
		k.jump.store(1, Ordering::Relaxed);
	}
	if sinks.is_empty() {
		commands.spawn((Dial, AudioPlayer(radios.add(Radio)), PlaybackSettings::ONCE.with_volume(Volume::Linear(0.0))));
		return;
	}
	if j.aboard && controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyR) {
		tuned.on = !tuned.on;
		tuned.song = None;
		if !tuned.on {
			state.message = Some(("Radio off".into(), 1.5));
		}
	}
	let on = j.aboard && j.leg().is_some() && tuned.on;
	k.play.store(on, Ordering::Relaxed);
	let song = k.song.load(Ordering::Relaxed);
	if on && RECORDS.get().is_some() && tuned.song != Some(song) && j.crash.is_none() {
		tuned.song = Some(song);
		state.message = Some((format!("On the radio: {}", SONGS[song as usize % SONGS.len()].name), 4.0));
	}
	// (Down a little while it's all gone black.)
	let loud = settings.master * settings.music * if j.crash.is_some() { 0.35 } else { 0.8 };
	for s in sinks.iter_mut().flatten() {
		let mut s = s;
		s.set_volume(Volume::Linear(loud));
	}
}
