// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! CLI catalog: `cli.*` keys in English, Spanish and German.

use hitos_core::i18n::E;

mod edit;
mod general;
mod home;
mod other;
mod portfolio;
mod refs;
mod usage;

pub const TABLES: &[&[E]] = &[general::T, home::T, edit::T, other::T, portfolio::T, refs::T, usage::T];
