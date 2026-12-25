//! Core of SeCaVa Forge.
//!
//! Everything that touches the decomp project lives here, independent of the
//! desktop shell, so it can be tested on its own. User-facing messages are not
//! written here: errors carry a stable `code` that the interface translates
//! (see `src/locales/*.json`).

pub mod base;
pub mod boot;
pub mod bps;
#[cfg(test)]
mod budget;
pub mod build;
pub mod classes;
pub mod copies;
pub mod cover;
mod cover_frlg;
mod cover_picture;
mod cover_words;
mod cpre;
pub mod drawings;
mod entries;
pub mod env;
pub mod error;
pub mod fsx;
pub mod gamedata;
pub mod hooks;
pub mod host;
pub mod items;
mod kept;
pub mod map;
pub mod mapedit;
pub mod menus;
pub mod moment;
pub mod moves;
pub mod movie;
mod names;
pub mod newgame;
pub mod owntiles;
mod page;
pub mod picture;
pub mod pieces;
pub mod place;
mod pokeart;
pub mod pokemon;
pub mod progress;
pub mod project;
pub mod rom;
pub mod rules;
pub mod scene;
pub mod settings;
pub mod sound;
pub mod sprite;
pub mod story;
pub mod things;
pub mod trainers;
pub mod turn;
pub mod wild;
pub mod words;

pub use error::{ForgeError, Result};
