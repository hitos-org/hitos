// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Programs and inserted projects (`program.rs`, `HIT-M…`).

use crate::i18n::E;

pub const T: &[E] = &[
    E("program.needs_start", "The program needs a valid start date", "El programa necesita una fecha de inicio válida", "Das Programm braucht ein gültiges Anfangsdatum"),
    E("program.no_subprojects", "The program has no subprojects", "El programa no tiene subproyectos", "Das Programm hat keine Teilprojekte"),
    E("program.bad_sub_id", "Invalid subproject id: {id} (no «:», «/» or «~»)", "Id de subproyecto inválido: {id} (sin «:», «/» ni «~»)", "Ungültige Teilprojekt-ID: {id} (ohne «:», «/» und «~»)"),
    E("program.duplicate_sub", "Duplicate subproject: {id}", "Subproyecto repetido: {id}", "Doppeltes Teilprojekt: {id}"),
    E("program.nested_program", "{id} is itself a program; in version 0.1 a subproject must be a plan", "{id} es a su vez un programa; en la versión 0.1 un subproyecto debe ser un plan", "{id} ist selbst ein Programm; in Version 0.1 muss ein Teilprojekt ein Plan sein"),
    E("program.in_sub", "in subproject {id}", "en el subproyecto {id}", "im Teilprojekt {id}"),
    E("program.stale", "{id} is not available: its last known dates are used ({start} → {finish}); the data is out of date. Its links with the program become informational", "{id} no está disponible: se usan sus últimas fechas conocidas ({start} → {finish}); dato desactualizado. Sus relaciones con el programa quedan como informativas", "{id} ist nicht verfügbar: es werden die zuletzt bekannten Termine verwendet ({start} → {finish}); die Daten sind veraltet. Seine Beziehungen zum Programm gelten nur noch zur Information"),
    E("program.unavailable", "{id} is not available ({source}) and the program has no last known dates for it (lastKnown)", "{id} no está disponible ({source}) y el programa no guarda sus últimas fechas conocidas (lastKnown)", "{id} ist nicht verfügbar ({source}) und das Programm speichert keine zuletzt bekannten Termine (lastKnown)"),
    E("program.stale_name", "{name} (out of date)", "{name} (desactualizado)", "{name} (veraltet)"),
    E("program.start_of", "Start of {name}", "Inicio de {name}", "Anfang von {name}"),
    E("program.resource_differs", "Resource {resource} is defined differently in {sub} than in {first}; the definition from {first} is used", "El recurso {resource} está definido de otra forma en {sub} que en {first}; se usa la definición de {first}", "Ressource {resource} ist in {sub} anders definiert als in {first}; es gilt die Definition aus {first}"),
    E("program.triggers_not_combined", "The triggers of {sub} are not combined: they stay in their file", "Los triggers de {sub} no se combinan: siguen en su archivo", "Die Trigger von {sub} werden nicht zusammengeführt: sie bleiben in ihrer Datei"),
    E("program.expected_ref", "Expected subproject:id, not {value}", "Se esperaba subproyecto:id, no {value}", "Erwartet wurde Teilprojekt:ID, nicht {value}"),
    E("program.missing_sub", "Subproject not found: {id}", "Subproyecto inexistente: {id}", "Teilprojekt nicht vorhanden: {id}"),
    E("program.sub_missing_item", "{sub} has no item {id}", "{sub} no tiene el elemento {id}", "{sub} hat keinen Vorgang {id}"),
    E("program.status_dates_differ", "The subprojects have different status dates; the latest is used ({date}, from {sub})", "Los subproyectos tienen fechas de estado distintas; se usa la más reciente ({date}, de {sub})", "Die Teilprojekte haben unterschiedliche Statusdaten; das späteste wird verwendet ({date}, aus {sub})"),
    E("program.baseline_name", "Active baselines of the subprojects", "Líneas base activas de los subproyectos", "Aktive Basispläne der Teilprojekte"),
    E("program.insert_program", "A program cannot be inserted; insert its subprojects one by one", "No se puede insertar un programa; inserta sus subproyectos uno a uno", "Ein Programm kann nicht eingefügt werden; füge seine Teilprojekte einzeln ein"),
    E("program.insert_invalid", "The project to insert is not valid: [{code}] {path} {message}", "El proyecto a insertar no es válido: [{code}] {path} {message}", "Das einzufügende Projekt ist ungültig: [{code}] {path} {message}"),
    E("program.not_in_target", "{id} does not exist in the target", "No existe {id} en el destino", "{id} ist im Ziel nicht vorhanden"),
    E("program.prefix_clash", "{id} clashes with the target and {new} also exists; use another --prefix", "{id} choca con el destino y {new} también existe; usa otro --prefijo", "{id} kollidiert mit dem Ziel und {new} ist ebenfalls vorhanden; verwende ein anderes --prefix"),
    E("program.renamed", "{n} ids clashed with the target and get the prefix {prefix}", "{n} ids chocaban con el destino y llevan el prefijo {prefix}", "{n} IDs kollidierten mit dem Ziel und erhalten das Präfix {prefix}"),
    E("program.calendar_renamed", "Calendar {id} differs in the target; it is added as {new}", "El calendario {id} es distinto en el destino; se añade como {new}", "Kalender {id} unterscheidet sich im Ziel; er wird als {new} hinzugefügt"),
    E("program.resource_kept", "Resource {id} already exists with another definition; the target's is used", "El recurso {id} ya existe con otra definición; se usa la del destino", "Ressource {id} ist bereits anders definiert; es gilt die Definition des Ziels"),
    E("program.dropped_baselines", "{n} baselines of the inserted project are dropped: save a new one for the whole", "Se descartan {n} líneas base del proyecto insertado: guarda una nueva del conjunto", "{n} Basispläne des eingefügten Projekts werden verworfen: speichere einen neuen für das Ganze"),
    E("program.dropped_triggers", "{n} triggers of the inserted project are dropped: review them and add them here if needed", "Se descartan {n} triggers del proyecto insertado: revísalos y añádelos aquí si hacen falta", "{n} Trigger des eingefügten Projekts werden verworfen: prüfe sie und füge sie hier bei Bedarf hinzu"),
    E("program.dropped_views", "{n} views of the inserted project are dropped", "Se descartan {n} vistas del proyecto insertado", "{n} Ansichten des eingefügten Projekts werden verworfen"),
    E("program.start_not_kept", "The start of the inserted project ({date}) is not kept: its tasks without a predecessor start with the target; add a link or a constraint if needed", "El inicio del proyecto insertado ({date}) no se conserva: sus tareas sin predecesora empiezan con el destino; añade una relación o una restricción si hace falta", "Der Anfang des eingefügten Projekts ({date}) bleibt nicht erhalten: seine Vorgänge ohne Vorgänger beginnen mit dem Ziel; füge bei Bedarf eine Beziehung oder Einschränkung hinzu"),
    E("program.inserted", "Inserted as {root}: {items} items, {links} links, {assignments} assignments", "Insertado como {root}: {items} elementos, {links} relaciones, {assignments} asignaciones", "Eingefügt als {root}: {items} Vorgänge, {links} Beziehungen, {assignments} Zuordnungen"),
];
