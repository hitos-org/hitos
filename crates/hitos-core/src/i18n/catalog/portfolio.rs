// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Portfolio overview (`portfolio`): the reasons behind each plan's traffic light.

use crate::i18n::E;

pub const T: &[E] = &[
    E("portfolio.r.slip", "Finishes {days} working days after the baseline", "Termina {days} días laborables después de la línea base", "Endet {days} Arbeitstage nach dem Basisplan"),
    E("portfolio.r.no_baseline", "No baseline: the slip cannot be measured", "Sin línea base: no se puede medir el desvío", "Kein Basisplan: Die Abweichung lässt sich nicht messen"),
    E("portfolio.r.cost", "Cost {pct} % over the baseline", "Costo un {pct} % por encima de la línea base", "Kosten {pct} % über dem Basisplan"),
    E("portfolio.r.baseline_no_cost", "The baseline has no costs: the cost overrun cannot be measured", "La línea base no tiene costos: no se puede medir el sobrecosto", "Der Basisplan enthält keine Kosten: Mehrkosten lassen sich nicht messen"),
    E("portfolio.r.deadline", "Misses a deadline: {list}", "No llega a una fecha límite: {list}", "Verfehlt einen Stichtag: {list}"),
    E("portfolio.r.late", "Late tasks: {n}", "Tareas atrasadas: {n}", "Verspätete Vorgänge: {n}"),
    E("portfolio.r.dependencies", "Dependencies on other plans at risk: {n}", "Dependencias de otros planes en riesgo: {n}", "Gefährdete Abhängigkeiten zu anderen Plänen: {n}"),
    E("portfolio.r.stale", "Not updated for {days} days (status date {date})", "Sin actualizar desde hace {days} días (fecha de estado {date})", "Seit {days} Tagen nicht aktualisiert (Statusdatum {date})"),
    E("portfolio.r.no_status", "No status date: progress is not being tracked", "Sin fecha de estado: no se registra el avance", "Kein Statusdatum: Der Fortschritt wird nicht erfasst"),
    E("portfolio.r.unavailable", "File not available: last known dates", "Archivo no disponible: últimas fechas conocidas", "Datei nicht verfügbar: letzte bekannte Termine"),
    E("portfolio.r.unavailable_none", "File not available and no known dates", "Archivo no disponible y sin fechas conocidas", "Datei nicht verfügbar, keine bekannten Termine"),
    E("portfolio.r.errors", "The plan cannot be calculated: {list}", "El plan no se puede calcular: {list}", "Der Plan lässt sich nicht berechnen: {list}"),
    E("portfolio.r.on_track", "On track", "En plazo", "Im Plan"),
    E("portfolio.s.red", "Off track", "Desviado", "Kritisch"),
    E("portfolio.s.amber", "At risk", "En riesgo", "Gefährdet"),
    E("portfolio.s.green", "On track", "En plazo", "Im Plan"),
    E("portfolio.s.unavailable", "Not available", "No disponible", "Nicht verfügbar"),
    E("portfolio.t.subject", "Portfolio status: {name} ({date})", "Estado de la cartera: {name} ({date})", "Portfoliostatus: {name} ({date})"),
    E("portfolio.t.head", "{name}, {date}: {red} off track, {amber} at risk, {green} on track.", "{name}, {date}: {red} desviados, {amber} en riesgo, {green} en plazo.", "{name}, {date}: {red} kritisch, {amber} gefährdet, {green} im Plan."),
    E("portfolio.t.unavailable", "Not available: {n}.", "No disponibles: {n}.", "Nicht verfügbar: {n}."),
    E("portfolio.t.worse", "Worse than last week: {n}.", "Peor que la semana pasada: {n}.", "Schlechter als letzte Woche: {n}."),
    E("portfolio.t.totals", "Cost {cost} against a budget of {budget} ({var}).", "Costo {cost} frente a un presupuesto de {budget} ({var}).", "Kosten {cost} bei einem Budget von {budget} ({var})."),
    E("portfolio.t.finish", "finish", "fin", "Ende"),
    E("portfolio.t.days", "working days", "días laborables", "Arbeitstage"),
    E("portfolio.t.since", "Since {date}:", "Desde el {date}:", "Seit {date}:"),
    E("portfolio.t.was", "was {status}", "antes {status}", "vorher {status}"),
    E("portfolio.t.moved", "finish {days} working days", "fin {days} días laborables", "Ende {days} Arbeitstage"),
    E("portfolio.t.cost_change", "cost {amount}", "costo {amount}", "Kosten {amount}"),
    E("portfolio.t.note", "Note: {text}", "Nota: {text}", "Notiz: {text}"),
    E("portfolio.t.milestones", "Milestones in the next {n} days", "Hitos de los próximos {n} días", "Meilensteine der nächsten {n} Tage"),
    E("portfolio.t.misses", "(misses its deadline, {date})", "(no llega a su fecha límite, {date})", "(verfehlt den Stichtag, {date})"),
    E("portfolio.t.overloads", "People overloaded across projects", "Personas sobrecargadas entre proyectos", "Überlastete Personen über Projekte hinweg"),
    E("portfolio.t.overload", "{person}: {days} days between {from} and {to}, up to {peak} % ({plans})", "{person}: {days} días entre el {from} y el {to}, hasta un {peak} % ({plans})", "{person}: {days} Tage zwischen {from} und {to}, bis zu {peak} % ({plans})"),
    E("portfolio.t.attached", "The attached report shows the details.", "El informe adjunto muestra el detalle.", "Der angehängte Bericht zeigt die Details."),
];
