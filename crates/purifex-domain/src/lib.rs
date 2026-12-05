//! The rules and the data of Purifex. No Windows, no threads, no disk, no
//! network: the system is reached only through the traits in [`ports`].
//! See `ARCHITECTURE.md`.

#![forbid(unsafe_code)]

pub mod analysis;
pub mod app_list;
pub mod app_traces;
pub mod apps;
pub mod batch;
pub mod bluetooth;
pub mod cleanup_log;
pub mod compare;
pub mod date;
pub mod device;
pub mod device_category;
pub mod diagnosis;
pub mod disk;
pub mod draw;
pub mod driver_candidate;
pub mod driver_offers;
pub mod driver_tiers;
pub mod drivers_view;
pub mod fix;
pub mod forced;
pub mod hunter;
pub mod icons;
pub mod junk;
pub mod log;
pub mod monitor;
pub mod overview;
pub mod path_list;
pub mod ports;
pub mod prep_step;
pub mod process_group;
pub mod quarantine;
pub mod reference;
pub mod report;
pub mod safeguard;
pub mod sample;
pub mod scan_mode;
pub mod search_step;
pub mod seeds;
pub mod session;
pub mod session_csv;
pub mod session_header;
pub mod session_id;
pub mod session_list;
pub mod startup;
pub mod text;
pub mod trace_rules;
pub mod trace_text;
pub mod ui_event;
pub mod uninstall_command;
pub mod version;
pub mod view;
mod view_changes;
pub mod windows_tools;
pub mod wizard;
pub mod worth_a_look;
pub mod yaml_key;
