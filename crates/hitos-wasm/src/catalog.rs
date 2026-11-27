// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! WASM interface's own texts (request errors). The rest comes from the core.

use hitos_core::i18n::E;

pub const T: &[E] = &[
    E("wasm.bad_json", "Invalid JSON: {error}", "JSON inválido: {error}", "Ungültiges JSON: {error}"),
    E("wasm.not_utf8", "The file is not UTF-8", "El archivo no es UTF-8", "Die Datei ist nicht UTF-8"),
    E("wasm.missing", "{field} is missing", "Falta {field}", "{field} fehlt"),
    E("wasm.missing_units", "units (or periods) is missing", "Falta units (o periods)", "units (oder periods) fehlt"),
    E("wasm.without_list", "without must be a list", "without debe ser una lista", "without muss eine Liste sein"),
    E("wasm.unknown_action", "Unknown action: {action}", "Acción desconocida: {action}", "Unbekannte Aktion: {action}"),
    E("wasm.unknown_fn", "Unknown function: {name}", "Función desconocida: {name}", "Unbekannte Funktion: {name}"),
    E("wasm.bad_shifts", "Invalid working hours: {value}", "Horario inválido: {value}", "Ungültige Arbeitszeit: {value}"),
    E("wasm.no_resource_none", "Resource {name} does not exist: the plan has no resources", "No existe el recurso {name}: el plan no tiene recursos", "Ressource {name} ist nicht vorhanden: der Plan hat keine Ressourcen"),
    E("wasm.no_resource", "Resource {name} does not exist. Resources in the plan: {known}", "No existe el recurso {name}. Recursos del plan: {known}", "Ressource {name} ist nicht vorhanden. Ressourcen im Plan: {known}"),
    E("wasm.resource_twice", "{id} appears twice", "{id} aparece dos veces", "{id} kommt zweimal vor"),
    E("wasm.bad_resource_value", "Invalid value for {id}: [{value}]", "Valor inválido para {id}: [{value}]", "Ungültiger Wert für {id}: [{value}]"),
];
