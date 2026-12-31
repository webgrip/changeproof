//! The part of changeproof that decides: what the evidence says, which criteria it proves, and whether the
//! package may leave CI. Nothing here runs a tool or touches the network.

pub mod card;
pub mod config;
pub mod criteria;
pub mod evidence;
pub mod film;
pub mod glob;
pub mod guard;
pub mod hurl;
pub mod junit;
pub mod learn;
pub mod patterns;
pub mod ploeg;
pub mod publish;
pub mod replay;
pub mod report;
pub mod story;
pub mod tape;
pub mod verdict;
pub mod visual;
pub mod web;
