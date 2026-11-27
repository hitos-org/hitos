// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Transactions (`ops.rs`, `HIT-P001`).

use crate::i18n::E;

pub const T: &[E] = &[
    E("ops.incomplete_path", "Incomplete path", "Ruta incompleta", "Unvollständiger Pfad"),
    E("ops.not_found", "{what} does not exist", "No existe {what}", "{what} ist nicht vorhanden"),
    E("ops.not_found_here", "Does not exist", "No existe", "Nicht vorhanden"),
    E("ops.target_not_object", "The target is not an object", "El destino no es un objeto", "Das Ziel ist kein Objekt"),
    E("ops.id_permanent", "An item's id cannot be changed: it is permanent", "El id de un elemento no se cambia: es permanente", "Die ID eines Vorgangs kann nicht geändert werden: sie ist dauerhaft"),
    E("ops.missing_value", "value is missing", "Falta value", "value fehlt"),
    E("ops.unknown_op", "Unknown operation: {op}", "Operación desconocida: {op}", "Unbekannte Operation: {op}"),
    E("ops.value_not_object", "The value must be an object", "El valor debe ser un objeto", "Der Wert muss ein Objekt sein"),
    E("ops.already_exists_here", "Already exists", "Ya existe", "Bereits vorhanden"),
    E("ops.already_exists", "{what} already exists", "Ya existe {what}", "{what} ist bereits vorhanden"),
    E("ops.dash_only_add", "With /- you can only add", "Con /- solo se puede añadir", "Mit /- kann nur hinzugefügt werden"),
    E("ops.new_needs_id", "The new item needs an id", "El nuevo elemento necesita id", "Das neue Element braucht eine ID"),
    E("ops.invalid_for_path", "Operation not valid for this path", "Operación no válida para esta ruta", "Operation für diesen Pfad nicht zulässig"),
    E("ops.unknown_path", "Unknown path", "Ruta desconocida", "Unbekannter Pfad"),
    E("ops.has_children", "{id} contains items; use cascade to remove them too", "{id} tiene elementos dentro; usa cascade para quitarlos también", "{id} enthält Vorgänge; mit cascade werden sie mitgelöscht"),
    E("ops.operation_n", "operation {n}", "operación {n}", "Operation {n}"),
    E("ops.expected_list", "A list of operations was expected", "Se esperaba una lista de operaciones", "Eine Liste von Operationen wurde erwartet"),
];
