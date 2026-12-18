//! Character models built from smooth meshes: the night security guard. Over two
//! metres of stooped, gaunt body in a zipped slate work jacket and a SECURITY cap,
//! a long craning neck, a small grey face with black pits for eyes and a thin
//! mouth stretched nearly ear to ear, and arms hanging to his knees that end in
//! long fingers with dark hooked nails. One hand holds his torch.
//!
//! Bodies are lathed: a vertical profile of elliptical cross-sections, so the
//! torso narrows at the waist and fills out at the chest, and the head is
//! egg-shaped rather than a ball. Limbs are tapered and hang from joint pivots
//! (`Joint`) that `gait` moves, from a walk captured on video (`mocap`).

use bevy::prelude::*;

pub mod clips;
pub mod gait;
mod mesh;
mod mocap;
pub mod officer;
mod rig;
mod siren;
mod text;

#[allow(unused_imports)]
pub use mesh::lathe;
pub use rig::{guard, outline};
#[allow(unused_imports)]
pub use siren::{
	frame, frame_for, head_height, pose, siren_head, step_of, stride_rate, Frame, PartKind, Pose, SirenJoint,
	SirenPart, FULL_STRIDE
};
#[allow(unused_imports)]
pub use text::security_text;

/// What a joint pivot is, for the walk animation.
#[derive(Clone, Copy, PartialEq)]
pub enum JointKind {
	Pelvis,
	Spine,
	Neck,
	Head,
	Hip,
	Knee,
	Ankle,
	Shoulder,
	Elbow,
	/// The shoulder and elbow of the arm holding the torch out: they don't swing.
	Held,
	Grip
}

#[derive(Component)]
pub struct Joint {
	pub kind:  JointKind,
	/// 0 for the left side, PI for the right: the stride phase offset.
	pub phase: f32,
	pub right: bool,
	pub rest:  Quat
}

pub struct GuardRig {
	/// The hand holding the torch: the spotlight goes here.
	pub torch_hand: Entity
}
