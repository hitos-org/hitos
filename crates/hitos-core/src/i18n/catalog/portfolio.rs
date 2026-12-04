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
];
