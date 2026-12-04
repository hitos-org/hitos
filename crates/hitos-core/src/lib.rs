// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Hitos core: format, validation and scheduling without clock, network or disk.

pub mod baseline;
pub mod calendar;
pub mod cost;
pub mod edit;
pub mod events;
pub mod hash;
pub mod i18n;
pub mod matching;
pub mod leveling;
pub mod model;
pub mod mspdi;
pub mod mspdi_export;
pub mod ops;
pub mod portfolio;
pub mod program;
pub mod reference;
pub mod resources;
pub mod review;
pub mod schedule;
pub mod share;
pub mod table;
pub mod triggers;
pub mod usage;
pub mod week;

pub use hash::input_hash;
pub use i18n::{Lang, Msg};
pub use model::{parse_plan, Diagnostic};
pub use schedule::{schedule, schedule_document, Options, Schedule, ENGINE};
