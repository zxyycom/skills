//! Eagle card metadata and object notes.

use super::*;

mod card;
mod note;

pub(in crate::resource_records::eagle) use card::{CardIdentity, CardView};
pub(in crate::resource_records::eagle) use card::{DisplayOutcome, DisplayResult};
pub(in crate::resource_records::eagle) use note::ObjectNote;
