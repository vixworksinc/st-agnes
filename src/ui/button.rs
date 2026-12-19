//! A clickable UI node, as Bevy's `Button` was up to 0.19: it brings the click state
//! (`Interaction`, still kept up to date by Bevy) and stops clicks reaching what's behind.
//! Bevy 0.20 made its own private on the way to a new kind of button; the menus here are
//! built on this one.

#![allow(deprecated)]

use bevy::{prelude::*, ui::FocusPolicy};

#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[require(Node, FocusPolicy::Block, Interaction)]
pub struct Button;
