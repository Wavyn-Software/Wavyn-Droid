//! The catalog of apps: the repository of F-Droid (https://f-droid.org/docs/All_our_APIs/), with free apps built from
//! their source code.
//!
//! - `index`: downloading the index of the repository and keeping it in a database of its own.
//! - `catalog`: searching in it and choosing the version of an app that suits this computer.
//! - `signed`: checking that the index is the one F-Droid signed.
//! - `routes`: the API (/api/catalog).

pub mod catalog;
pub mod index;
pub mod routes;
mod signed;

pub const REPOSITORY: &str = "https://f-droid.org/repo";
