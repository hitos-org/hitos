// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Matching resources against the shared pool (`matching.rs`).

use crate::i18n::E;

pub const T: &[E] = &[
    E("match.same_email", "same email ({value})", "mismo correo ({value})", "gleiche E-Mail ({value})"),
    E("match.same_code", "same code ({value})", "mismo código ({value})", "gleicher Code ({value})"),
    E("match.same_name", "same name", "mismo nombre", "gleicher Name"),
    E("match.learned_alias", "learned alias ({value})", "alias aprendido ({value})", "gelernter Alias ({value})"),
    E("match.same_name_no_legal_form", "same name without the legal form", "mismo nombre sin la forma jurídica", "gleicher Name ohne Rechtsform"),
    E("match.nickname", "{a} is a nickname for {b}", "{a} es diminutivo de {b}", "{a} ist eine Koseform von {b}"),
    E("match.nickname_surnames", "{a} is a nickname for {b} and the surnames match", "{a} es diminutivo de {b} y coinciden los apellidos", "{a} ist eine Koseform von {b} und die Nachnamen stimmen überein"),
    E("match.initial_surnames", "same initial and surnames", "misma inicial y apellidos", "gleiche Initiale und Nachnamen"),
    E("match.prefix", "{a} is the beginning of {b}", "{a} es el comienzo de {b}", "{a} ist der Anfang von {b}"),
    E("match.prefix_surnames", "{a} is the beginning of {b} and the surnames match", "{a} es el comienzo de {b} y coinciden los apellidos", "{a} ist der Anfang von {b} und die Nachnamen stimmen überein"),
    E("match.same_first_name", "same first name", "mismo nombre de pila", "gleicher Vorname"),
    E("match.similar_name", "similar name ({percent} %)", "nombre parecido ({percent} %)", "ähnlicher Name ({percent} %)"),
    E("match.map_help", "decision: the id of the pool resource, \"new\" or \"ignore\". Empty ones are rejected when applying.", "decision: el id del recurso del fondo, \"nuevo\" o \"ignorar\". Las vacías se rechazan al aplicar.", "decision: die ID der Pool-Ressource, \"neu\" oder \"ignorieren\". Leere werden beim Anwenden abgelehnt."),
    E("match.map_no_list", "The map has no resources list", "El mapa no tiene la lista resources", "Die Zuordnungsdatei hat keine Liste resources"),
    E("match.map_entry_no_resource", "Map entry without resource", "Entrada del mapa sin resource", "Eintrag ohne resource in der Zuordnungsdatei"),
    E("match.map_pending", "Decisions are missing in the map for: {ids}", "Faltan decisiones en el mapa para: {ids}", "In der Zuordnungsdatei fehlen Entscheidungen für: {ids}"),
    E("match.plan_no_resource", "The plan has no resource {id}", "El plan no tiene el recurso {id}", "Der Plan hat keine Ressource {id}"),
    E("match.pool_no_resource", "The pool has no resource {id}", "El fondo no tiene el recurso {id}", "Der Pool hat keine Ressource {id}"),
    E("match.note_alias", "Alias learned: {name} → {pool_name}", "Alias aprendido: {name} → {pool_name}", "Alias gelernt: {name} → {pool_name}"),
    E("match.note_new", "New in the pool: {name} ({id})", "Nuevo en el fondo: {name} ({id})", "Neu im Pool: {name} ({id})"),
    E("match.note_merged", "{id} merges with {other}, already in the plan", "{id} se funde con {other} ya presente en el plan", "{id} wird mit dem bereits im Plan vorhandenen {other} zusammengeführt"),
    E("match.note_duplicate_assignment", "{task} already had {resource} assigned; the duplicate assignment of {original} is removed", "{task} ya tenía asignado a {resource}; se quita la asignación repetida de {original}", "{task} war {resource} bereits zugeordnet; die doppelte Zuordnung von {original} wird entfernt"),
];
