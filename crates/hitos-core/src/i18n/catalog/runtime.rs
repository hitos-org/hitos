// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Core triggers and events.

use crate::i18n::E;

pub const T: &[E] = &[
    E("trigger.not_boolean", "the condition does not return a boolean: {value}", "la condición no devuelve un booleano: {value}", "die Bedingung liefert keinen booleschen Wert: {value}"),
    E("trigger.unknown_action", "unknown action: {action}", "acción desconocida: {action}", "unbekannte Aktion: {action}"),
];
