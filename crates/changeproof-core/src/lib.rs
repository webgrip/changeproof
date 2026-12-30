//! The part of changeproof that decides: what the evidence says, which criteria it proves, and whether the
//! package may leave CI. Nothing here runs a tool or touches the network.

pub mod criteria;
pub mod evidence;
pub mod guard;
pub mod report;
pub mod verdict;
