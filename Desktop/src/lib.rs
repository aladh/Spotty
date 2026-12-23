mod artwork;
pub mod core;
#[cfg(feature = "demo")]
mod demo;
pub mod model;
mod state;

#[cfg(not(feature = "demo"))]
mod host;
mod shell;
#[cfg(all(feature = "demo", test))]
mod tests;
mod ui;

#[cfg(feature = "demo")]
pub use demo::scenes::run_demo;
