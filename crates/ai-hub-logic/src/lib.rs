//! Logique pure d'AI Hub, volontairement sans dépendance à Tauri (audit E4) :
//! `cargo test` n'a pas à lier tao/wry, donc pas de plantage 0xc0000139 sous Windows.

pub mod migrate;
pub mod names;
pub mod persist;
pub mod policy;
pub mod providers;

pub use migrate::{migrate_legacy_data, MigrationReport};
pub use names::{clean_name, normalize_name};
pub use persist::{read_state, report_startup_error, ReadOutcome, StateWriter};
pub use policy::{
    canonical_uuid, due_ids, nav_scheme_ok, popup_policy, purge_targets, PopupAction, PurgeRefused,
};
pub use providers::{
    check_navigable, classify_for, provider, provider_or_default, Provider, DEFAULT_PROVIDER_ID,
    PROVIDERS,
};
