//! Store accounts: games from a connected store show up in the library,
//! can be installed from there, and run like any other game.
//!
//! Laufzeit does the part it is good at — the prefix, the runner, the launch
//! — and leaves the store's own protocol to a command line tool that's made
//! for it (`helpers`): logging in, listing the account's games, downloading
//! and installing them, and the account's arguments every launch of an
//! online game needs. Each store is a module of its own (`epic`, `gog`,
//! `amazon`); what the frontend sees is the same for all of them. Another
//! store would add a `StoreKind` variant, a module next to these and its
//! pinned tool.

mod accounts;
mod install;
mod install_defaults;
mod install_steps;
mod launch;
mod library;
mod partial;
mod running;
mod tools;
mod uninstall;

pub use accounts::{
    connect_store, disconnect_store, list_store_accounts, login_store_in_app, open_store_login,
    prepare_store_login,
};
use install::install_failed;
pub use install::{
    install_store_game, StoreInstallFinishedPayload, StoreInstallInfo, StoreInstallOptions,
};
pub use install_defaults::{free_disk_space, get_store_install_defaults};
use install_steps::{amazon_installed, epic_installed, gog_installed};
pub use launch::{launch_command, mark_prerequisites_installed, StoreLaunch};
use library::title_of;
pub use library::{file_safe, list_store_games, sync_store_library, StoreLibraryEntry};
pub use partial::{delete_partial_install, list_partial_installs};
pub use running::{
    cancel_store_install, end_all_installs, ensure_not_changing, list_store_installs,
    StoreInstallProgressPayload, StoreInstalls,
};
use running::{claim_store_install, install_running, run_install};
pub use tools::epic_metadata_file;
use tools::{command_failed, gogdl, legendary, nile, store_dir, write_private};
pub use uninstall::uninstall_store_game;

pub mod amazon;
pub mod cloud;
pub mod epic;
pub mod gog;
pub mod helpers;
pub mod login_window;
pub mod maintain;

#[cfg(test)]
mod tests;
