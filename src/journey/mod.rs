//! The story: four of you in an old van, hired by text message to fetch what three shut-up
//! buildings have on the people who run the town. It's all one map (`roads`): you drive it
//! from end to end, and get out where the job is.

use std::sync::atomic::{AtomicBool, Ordering};

use bevy::prelude::*;

use crate::{
	player::{Player, Seat},
	world::MapChoice,
	Controls
};

pub mod autos;
pub mod cabin;
pub mod deck;
pub mod drive;
mod flow;
pub mod gps;
pub mod hands;
pub mod land;
pub mod noise;
pub mod paint;
pub mod phone;
pub mod radio;
pub mod roads;
pub mod scene;
pub mod share;
pub mod store;
pub mod traffic;
mod trial;

use roads::{net, Site};

static STORY: AtomicBool = AtomicBool::new(false);
static AWAY: AtomicBool = AtomicBool::new(false);
/// On the road before the weather's turned.
static DRY: AtomicBool = AtomicBool::new(false);

/// Is it the story that's being played (not one of the levels by itself)?
pub fn on() -> bool {
	STORY.load(Ordering::Relaxed)
}

pub fn set(on: bool) {
	STORY.store(on, Ordering::Relaxed);
	if !on {
		AWAY.store(false, Ordering::Relaxed);
	}
}

/// Are you on the road, or at the store: anywhere that isn't the level itself?
pub fn away() -> bool {
	AWAY.load(Ordering::Relaxed)
}

static DONE: AtomicBool = AtomicBool::new(false);
/// (Trying it out: taken as found.)
static FORCE: AtomicBool = AtomicBool::new(false);

pub fn forced() -> bool {
	FORCE.load(Ordering::Relaxed)
}

/// The level says whether everything it wants found has been.
pub fn found(all: bool) {
	DONE.store(all, Ordering::Relaxed);
}

/// Is this the last of them, where it ends?
pub fn last() -> bool {
	!crate::world::pages()
}

static GOAL: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

/// What there is to do, when it's the story's to say and not the level's.
pub fn goal() -> Option<(String, String)> {
	GOAL.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_goal(
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	basket: Res<store::Basket>
) {
	let place = gps::place(j.stage);
	let g = if title.on {
		None
	} else if j.leg().is_some() {
		Some(if !j.aboard {
			("Get back in the van.".into(), "E, at the van.".into())
		} else if j.there {
			("You're here. Get out.".into(), "Press E.".into())
		} else {
			(format!("Drive to {place}."), "Follow the blue line. W go, S brake, A D steer, Space handbrake. T phone, R radio.".into())
		})
	} else if j.stage == Stage::Store {
		let left: Vec<&str> = store::LIST.iter().zip(basket.got).filter(|(_, g)| !g).map(|(l, _)| l.0).collect();
		Some(if left.is_empty() {
			("Get back in the van.".into(), "E, by the driver's door.".into())
		} else {
			("Get what's on the list.".into(), left.join(", "))
		})
	} else if j.stage != Stage::Hospital && DONE.load(Ordering::Relaxed) {
		Some(("That's all of it. Get back to the van.".into(), "Out the way you came in. E, at the van.".into()))
	} else {
		None
	};
	*GOAL.lock().unwrap_or_else(|e| e.into_inner()) = g;
}

pub fn dry() -> bool {
	on() && DRY.load(Ordering::Relaxed)
}

pub fn not_away() -> bool {
	!away()
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum Stage {
	#[default]
	DriveStore,
	Store,
	DriveMall,
	Mall,
	DriveSchool,
	School,
	DriveHospital,
	Hospital
}

pub const STAGES: [Stage; 8] = [
	Stage::DriveStore,
	Stage::Store,
	Stage::DriveMall,
	Stage::Mall,
	Stage::DriveSchool,
	Stage::School,
	Stage::DriveHospital,
	Stage::Hospital
];

impl Stage {
	/// The way there, if you're on your way somewhere.
	pub fn leg(self) -> Option<usize> {
		match self {
			Stage::DriveStore => Some(0),
			Stage::DriveMall => Some(1),
			Stage::DriveSchool => Some(2),
			Stage::DriveHospital => Some(3),
			_ => None
		}
	}
	/// Which level's standing while it's on.
	pub fn level(self) -> MapChoice {
		match self {
			Stage::DriveStore | Stage::Store | Stage::DriveMall | Stage::Mall => MapChoice::Mall,
			Stage::DriveSchool | Stage::School => MapChoice::School,
			Stage::DriveHospital | Stage::Hospital => MapChoice::Abandoned
		}
	}
	pub fn next(self) -> Stage {
		STAGES[(self as usize + 1).min(STAGES.len() - 1)]
	}
}

pub fn site(map: MapChoice) -> Site {
	match map {
		MapChoice::School => Site::School,
		MapChoice::Abandoned => Site::Hospital,
		_ => Site::Mall
	}
}

#[derive(Resource)]
pub struct Journey {
	pub stage: Stage,
	/// The level that's standing: the world's origin is its origin.
	pub here:  Site,
	pub van:   drive::Van,
	/// How far along the way there you are.
	pub s:     f32,
	/// In the van?
	pub aboard: bool,
	/// Which seat's yours (0 drives).
	pub seat:  usize,
	/// Stopped where you're going.
	pub there: bool,
	/// Since the crash, and what it was.
	pub crash: Option<(f32, &'static str)>,
	/// Off the way there for this long.
	lost:      f32,
	/// Someone who knows the way is driving (for trying things out).
	pub pilot: bool,
	pub feet:  drive::Feet,
	/// What's on the road near you, to hit.
	pub blocks: Vec<drive::Block>,
	/// What the one ahead of you in your lane is doing: how far, how fast.
	pub lead:  Option<(f32, f32)>,
	pub jolt:  f32,
	pub t:     f32
}

impl Default for Journey {
	fn default() -> Self {
		let mut van = drive::Van::default();
		van.put(&net().legs[0].pts[0], 25.0);
		Journey {
			stage: Stage::DriveStore,
			here: Site::Mall,
			van,
			s: 0.0,
			aboard: true,
			seat: 0,
			there: false,
			crash: None,
			lost: 0.0,
			pilot: false,
			feet: default(),
			blocks: Vec::new(),
			lead: None,
			jolt: 0.0,
			t: 0.0
		}
	}
}

impl Journey {
	pub fn leg(&self) -> Option<&'static roads::Leg> {
		self.stage.leg().map(|l| &net().legs[l])
	}
	/// How much of the day's left: 1 as you set off, 0 once it's night.
	pub fn day(&self) -> f32 {
		match self.stage {
			Stage::DriveStore => 1.0 - 0.45 * (self.s / net().legs[0].len()).clamp(0.0, 1.0),
			Stage::Store => 0.55,
			Stage::DriveMall => 0.55 * (1.0 - (self.s / 1150.0).clamp(0.0, 1.0)),
			_ => 0.0
		}
	}
	/// Where a place on the map is in the world as it's laid out.
	pub fn local(
		&self,
		p: Vec2,
		y: f32
	) -> Vec3 {
		let q = p - self.here.at();
		Vec3::new(q.x, y, q.y)
	}
	/// Start a stage at its beginning.
	pub fn begin(
		&mut self,
		stage: Stage
	) {
		self.stage = stage;
		self.s = 0.0;
		self.there = false;
		self.crash = None;
		self.lost = 0.0;
		self.aboard = stage.leg().is_some();
		if let Some(l) = self.leg() {
			// (Left somewhere else by the building? Then that's where it still is.)
			if stage == Stage::DriveStore || self.van.at.distance(l.pts[0].flat()) < 14.0 || self.van.at.distance(l.pts[0].flat()) > 110.0 {
				self.van.put(&l.pts[0], if stage == Stage::DriveStore { 25.0 } else { 0.0 });
			}
		}
	}
}

/// Part of something of the story's (its shape may already be on the card).
#[derive(Component)]
pub struct Laid;

pub struct JourneyPlugin;

impl Plugin for JourneyPlugin {
	fn build(
		&self,
		app: &mut App
	) {
		app.init_resource::<Journey>()
			.init_resource::<phone::Phone>()
			.init_resource::<store::Basket>()
			.add_systems(PreStartup, arrive.run_if(on))
			.add_systems(PostStartup, (resume, (scene::setup, (hands::setup, store::setup)).chain(), phone::setup, traffic::setup, noise::setup).run_if(on))
			.add_systems(
				Update,
				(traffic::drive, wheel, seat).chain().after(crate::player::look).before(crate::player::movement).run_if(on)
			)
			.add_systems(
				Update,
				(lock_in, set_goal, land::stream, scene::show, scene::light.after(crate::render::storm::light), scene::hush, scene::lamps, phone::messages, phone::maps, hands::hold, traffic::show, noise::play).after(seat).run_if(on)
			);
		app.add_systems(Update, share::dress)
			.add_systems(Update, share::follow.after(crate::player::look).before(seat).run_if(on))
			.add_systems(Update, (share::tell, share::seats, empty_hands).after(seat).run_if(on));
		app.add_systems(Update, (store::shop.after(crate::interact::interact), doors.after(store::shop)).run_if(on));
		radio::plugin(app);
		app.add_systems(Update, radio::play.after(seat));
		if trial::asked() {
			set(true);
			if flow::asked() {
				app.add_systems(Update, flow::flow.before(wheel).before(crate::interact::interact));
			} else {
				app.add_systems(Update, trial::run.before(wheel));
			}
		}
	}
}

/// In and out of the van, where the story lets you.
fn doors(
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	title: Res<crate::title::Title>,
	basket: Res<store::Basket>,
	mut j: ResMut<Journey>,
	mut player: ResMut<Player>,
	mut state: ResMut<crate::interact::InteractState>,
	mut menu: ResMut<crate::settings::Menu>,
	net: Res<crate::net::Net>,
	story: Res<crate::story::Story>
) {
	if title.on || menu.restart || story.outcome != crate::story::Outcome::Playing {
		return;
	}
	let press = controls.locked && !controls.frozen && keys.just_pressed(KeyCode::KeyE);
	// Whoever drives says when: out together, and off again together.
	let rides = crate::net::is_client();
	if j.aboard {
		state.prompt = (j.there && !rides).then(|| "Get out".into());
		if !press {
			return;
		}
		if !j.there {
			state.message = Some((format!("Not till you're at {}.", gps::place(j.stage)), 2.5));
			return;
		}
		if rides {
			state.message = Some(("The driver opens the doors.".into(), 2.5));
		} else if j.stage.leg().is_some() {
			let next = j.stage.next();
			step_out(&mut j, &mut player, next);
		}
		return;
	}
	let late = share::missing(&net, j.local(j.van.at, 0.0));
	if j.stage == Stage::Store {
		let d = Vec3::new(player.pos.x, 0.0, player.pos.z).distance(j.local(j.van.at, 0.0));
		if d < 3.2 {
			if basket.done() && rides {
				state.prompt = Some("Waiting for the driver".into());
			} else if let (true, Some(who)) = (basket.done(), &late) {
				state.prompt = Some(format!("Waiting for {who}"));
			} else if basket.done() {
				state.prompt = Some("Get in".into());
				if press {
					j.begin(Stage::DriveMall);
				}
			} else if state.prompt.is_none() {
				state.prompt = Some("Not yet: there's still the list".into());
			}
		}
		return;
	}
	// Back at the van from a building: on to the next.
	let near = Vec3::new(player.pos.x, 0.0, player.pos.z).distance(j.local(j.van.at, 0.0)) < 3.4;
	if !near || j.stage == Stage::Hospital || state.prompt.is_some() {
		return;
	}
	if !DONE.load(Ordering::Relaxed) {
		state.prompt = Some("Not yet: it's not all been found".into());
		return;
	}
	if rides {
		state.prompt = Some("Waiting for the driver".into());
		return;
	}
	if let Some(who) = late {
		state.prompt = Some(format!("Waiting for {who}"));
		return;
	}
	state.prompt = Some("Get in, and go".into());
	if press {
		let next = j.stage.next();
		j.begin(next);
		DONE.store(false, Ordering::Relaxed);
		menu.level = Some(next.level());
		menu.onward = true;
		menu.restart = true;
	}
}

/// Out of your own side of the van, and on to what's next.
fn step_out(
	j: &mut Journey,
	player: &mut Player,
	stage: Stage
) {
	let side = if j.seat % 2 == 0 { 1.0 } else { -1.0 } * std::f32::consts::FRAC_PI_2;
	let back = if j.seat > 1 { -1.0 } else { 0.4 };
	let out = |side: f32| j.van.at + drive::ahead(j.van.yaw + side) * 1.9 + drive::ahead(j.van.yaw) * back;
	// (Parked right up against a wall: the other side.)
	let wall = |p: Vec2| roads::SITES.iter().any(|s| {
		let (a, b) = roads::walls(*s);
		p.clamp(a, b).distance(p) < 0.4
	});
	let at = if wall(out(side)) { out(-side) } else { out(side) };
	let at = j.local(at, 0.02);
	j.stage = stage;
	j.aboard = false;
	j.there = false;
	DONE.store(false, Ordering::Relaxed);
	player.seat = None;
	player.set_spawn(at, std::f32::consts::PI);
}

/// Nothing in your hands on the way: the torch comes out where it's dark.
fn empty_hands(
	torch: Option<ResMut<crate::viewmodel::FlashlightState>>,
	mut was: Local<bool>
) {
	let Some(mut torch) = torch else { return };
	if away() {
		if torch.on {
			torch.on = false;
		}
	} else if *was {
		torch.on = true;
	}
	*was = away();
}

/// Put back where you were, when the world's been built again.
fn resume(
	mut j: ResMut<Journey>,
	mut player: ResMut<Player>
) {
	DONE.store(false, Ordering::Relaxed);
	FORCE.store(false, Ordering::Relaxed);
	j.crash = None;
	if j.aboard {
		player.yaw = j.van.yaw;
		player.pitch = -0.04;
	}
	if j.stage == Stage::Store {
		let side = drive::ahead(j.van.yaw + std::f32::consts::FRAC_PI_2);
		let at = j.local(j.van.at + side * 1.9, 0.02);
		player.set_spawn(at, std::f32::consts::PI);
	}
}

/// Once you're in, you're in, till it's all been found.
fn lock_in(
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	story: Res<crate::story::Story>,
	mut player: ResMut<Player>,
	mut state: ResMut<crate::interact::InteractState>,
	mut inside: Local<Option<Vec3>>
) {
	let level = matches!(j.stage, Stage::Mall | Stage::School | Stage::Hospital);
	if title.on || !level || j.aboard || DONE.load(Ordering::Relaxed) || story.outcome != crate::story::Outcome::Playing || crate::backrooms::inside(player.pos) {
		*inside = None;
		return;
	}
	let p = player.pos;
	if crate::outside::from_building(p.x, p.z) <= 0.0 {
		let (a, b) = crate::story::building();
		// (A good step over the threshold before it shuts behind you.)
		if inside.is_some() || (p.x - a.x).min(b.x - p.x).min(p.z - a.y).min(b.y - p.z) > 1.2 {
			if inside.is_none() {
				state.message = Some(("The doors have locked behind you.".into(), 4.0));
			}
			*inside = Some(p);
		}
	} else if let Some(was) = *inside {
		// (Moved a long way at once: that was a restart, not a step.)
		if was.distance(p) > 4.0 {
			*inside = None;
			return;
		}
		player.pos = was;
		player.vel.x = 0.0;
		player.vel.z = 0.0;
		state.message = Some(("Locked. There's no leaving till it's all been found.".into(), 2.5));
	}
}

/// The level that's about to be built is where the world's origin goes.
fn arrive(
	map: Res<MapChoice>,
	mut j: ResMut<Journey>
) {
	j.here = site(*map);
	AWAY.store(j.stage.leg().is_some() || j.stage == Stage::Store, Ordering::Relaxed);
}

/// The van, from whoever's at the wheel.
fn wheel(
	time: Res<Time>,
	keys: Res<ButtonInput<KeyCode>>,
	controls: Res<Controls>,
	title: Res<crate::title::Title>,
	colliders: Res<crate::world::Colliders>,
	mut j: ResMut<Journey>,
	mut player: ResMut<Player>
) {
	let dt = time.delta_secs().min(0.05);
	let j = &mut *j;
	AWAY.store(!title.on && (j.aboard || j.stage == Stage::Store || j.stage.leg().is_some()), Ordering::Relaxed);
	DRY.store(AWAY.load(Ordering::Relaxed) && j.day() > 0.05, Ordering::Relaxed);
	j.jolt = (j.jolt - dt * 1.6).max(0.0);
	if title.on || !j.aboard {
		return;
	}
	j.t += dt;
	// (Riding along: `share::follow`.)
	if crate::net::is_client() {
		return;
	}
	let Some(leg) = j.leg() else { return };
	// After a crash: black, and back on the road a little way before it.
	if let Some((t, why)) = j.crash {
		let t = t + dt;
		j.crash = Some((t, why));
		if t > 2.4 {
			let back = (j.s - 45.0).clamp(0.0, (leg.len() - 60.0).max(0.0));
			j.van.put(&roads::at(&leg.pts, back), 0.0);
			player.yaw = j.van.yaw;
			player.pitch = 0.0;
			j.s = back;
			j.lost = 0.0;
			j.crash = None;
		}
		j.van.u *= (-dt * 2.5).exp();
		j.van.v *= (-dt * 2.5).exp();
		j.van.spin *= (-dt * 2.5).exp();
	}
	let live = controls.locked && !controls.frozen && j.crash.is_none();
	let key = |k: KeyCode| live && keys.pressed(k);
	let feet = if j.pilot {
		drive::pilot(&j.van, leg, j.s, j.lead)
	} else {
		let (go, stop) = j.van.shifter(key(KeyCode::KeyW) || key(KeyCode::ArrowUp), key(KeyCode::KeyS) || key(KeyCode::ArrowDown));
		Feet {
			go,
			stop: if j.crash.is_some() { 1.0 } else { stop },
			steer: (key(KeyCode::KeyD) || key(KeyCode::ArrowRight)) as i32 as f32 - (key(KeyCode::KeyA) || key(KeyCode::ArrowLeft)) as i32 as f32,
			hand: key(KeyCode::Space)
		}
	};
	j.feet = feet;
	let wet = 1.0 - j.day();
	let was = j.van.yaw;
	let n = (dt * 240.0).ceil().max(1.0) as usize;
	for _ in 0..n {
		j.van.step(feet, wet, dt / n as f32);
	}
	let mut solid = j.blocks.clone();
	standing(j.van.at, j.here, &colliders.0, &mut solid);
	let hit = j.van.ground(&solid);
	if let Some(hit) = hit {
		j.jolt = j.jolt.max((hit / 9.0).min(1.0));
		if drive::crash(hit) && j.crash.is_none() {
			j.crash = Some((0.0, "YOU CRASHED"));
		}
	}
	player.yaw += j.van.yaw - was;
	let (s, off) = leg.nearest(j.van.at, Some(j.s));
	// (Going round and round doesn't get you any further.)
	let to = (j.stage != Stage::DriveStore).then(|| site(j.stage.next().level()));
	let near = leg.len() - j.s < 160.0;
	if off < 30.0 || (near && roads::yard(j.van.at).is_some()) {
		j.s = if off < 30.0 { s } else { j.s };
		j.lost = 0.0;
	} else {
		j.lost += dt;
		if (off > 130.0 || j.lost > 12.0) && j.crash.is_none() {
			j.crash = Some((0.9, "WRONG WAY"));
		}
	}
	// Anywhere you've stopped by the place will do.
	j.there = near && roads::parked_at(j.van.at, to) && j.van.speed() < 0.6;
}

/// What's really standing near the van on the ground round a building: its walls, trees, posts,
/// other cars. (Nothing that's on the road itself: that's kept clear.)
fn standing(
	van: Vec2,
	here: Site,
	boxes: &[crate::world::Aabb],
	out: &mut Vec<drive::Block>
) {
	if roads::yard(van).is_none() {
		return;
	}
	for s in roads::SITES {
		let (a, b) = roads::walls(s);
		if van.clamp(a, b).distance(van) < 8.0 {
			out.push(drive::Block::still(a, b));
		}
	}
	let o = here.at();
	for c in boxes {
		// (Kerbs and litter it rides over, branches and signs it goes under; and the level's own
		// edge, which is only there for people on foot.)
		if c.max.y < 0.4 || c.min.y > 1.5 || c.max.y > 25.0 && c.min.abs().max_element() > 100.0 {
			continue;
		}
		let (a, b) = (Vec2::new(c.min.x, c.min.z) + o, Vec2::new(c.max.x, c.max.z) + o);
		if van.clamp(a, b).distance(van) > 6.0 {
			continue;
		}
		let mid = (a + b) * 0.5;
		let road = net().near(mid).iter().any(|n| n.side.abs() < net().roads[n.road].kind.half() + 0.7);
		if !road {
			out.push(drive::Block::still(a, b));
		}
	}
}

use drive::Feet;

/// Strapped in: your eyes go where the van goes.
fn seat(
	j: Res<Journey>,
	title: Res<crate::title::Title>,
	mut player: ResMut<Player>,
	mut was: Local<bool>
) {
	if !j.aboard || title.on {
		if *was {
			*was = false;
			player.seat = None;
			crate::tv::set_focus(None);
		}
		return;
	}
	let turn = j.van.turn();
	let base = j.local(j.van.at, j.van.y + j.van.heave.x);
	if !*was {
		*was = true;
		player.yaw = j.van.yaw;
		player.pitch = -0.04;
	}
	let shake = j.jolt * j.jolt * 0.05;
	let rattle = Vec3::new((j.t * 71.0).sin(), (j.t * 93.0).sin(), (j.t * 57.0).sin()) * shake;
	let eye = base + turn * (autos::SEATS[j.seat.min(3)] + autos::EYE + rattle);
	player.seat = Some(Seat { eye, turn, yaw: j.van.yaw });
	player.pos = base;
	// What you're looking at: the road, or the dash.
	let off = (player.yaw - j.van.yaw).abs();
	crate::tv::set_focus(Some(if player.pitch < -0.22 && off < 1.0 { 0.75 } else { 14.0 }));
}
