// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Core catalog tables, by area.

use crate::i18n::E;

mod common;
mod diag;
mod edit;
mod import;
mod matching;
mod ops;
mod portfolio;
mod program;
mod reference;
mod review;
mod runtime;
mod share;
mod week;

pub const TABLES: &[&[E]] = &[common::T, diag::T, edit::T, import::T, matching::T, ops::T, portfolio::T, program::T, reference::T, review::T, runtime::T, share::T, week::T];
