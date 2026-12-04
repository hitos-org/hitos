// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Portfolio (`hitos portfolio`, the overview page and the start screen's "New portfolio").

use hitos_core::i18n::E;

pub const T: &[E] = &[
    E("cli.usage.portfolio",
r#"  hitos portfolio <portfolio.hitos> [--json] [--today YYYY-MM-DD]   (status of all its plans, worst first)
  hitos portfolio new <portfolio.hitos> --name text <plan.hitos>…   (a portfolio with these plans)"#,
r#"  hitos portfolio <cartera.hitos> [--json] [--hoy AAAA-MM-DD]   (estado de todos sus planes, el peor primero)
  hitos portfolio new <cartera.hitos> --nombre texto <plan.hitos>…   (una cartera con estos planes)"#,
r#"  hitos portfolio <portfolio.hitos> [--json] [--today JJJJ-MM-TT]   (Status aller Pläne, der schlechteste zuerst)
  hitos portfolio new <portfolio.hitos> --name text <plan.hitos>…   (ein Portfolio mit diesen Plänen)"#),
    E("cli.pf.cannot_read", "Cannot read {file}", "No se puede leer {file}", "{file} kann nicht gelesen werden"),
    E("cli.pf.not_portfolio", "{file} is a plan, not a portfolio", "{file} es un plan, no una cartera", "{file} ist ein Plan, kein Portfolio"),
    E("cli.pf.no_plans", "Choose at least one plan", "Elige al menos un plan", "Wählen Sie mindestens einen Plan"),
    E("cli.pf.nested", "{file} is a portfolio: a portfolio holds plans, not other portfolios", "{file} es una cartera: una cartera reúne planes, no otras carteras", "{file} ist ein Portfolio: Ein Portfolio enthält Pläne, keine anderen Portfolios"),
    E("cli.pf.exists", "{file} already exists", "{file} ya existe", "{file} existiert bereits"),
    E("cli.pf.created", "Created {file} with {n} plans", "Creada {file} con {n} planes", "{file} mit {n} Plänen erstellt"),
    E("cli.pf.title", "{name}: {red} red, {amber} amber, {green} green, {unavailable} not available", "{name}: {red} en rojo, {amber} en ámbar, {green} en verde, {unavailable} no disponibles", "{name}: {red} rot, {amber} gelb, {green} grün, {unavailable} nicht verfügbar"),
    E("cli.pf.title_page", "Portfolio", "Cartera", "Portfolio"),
    E("cli.pf.red", "Off track", "Desviado", "Kritisch"),
    E("cli.pf.amber", "At risk", "En riesgo", "Gefährdet"),
    E("cli.pf.green", "On track", "En plazo", "Im Plan"),
    E("cli.pf.unavailable", "Not available", "No disponible", "Nicht verfügbar"),
    E("cli.pf.h_status", "Status", "Estado", "Status"),
    E("cli.pf.h_project", "Project", "Proyecto", "Projekt"),
    E("cli.pf.h_why", "Why", "Motivo", "Grund"),
    E("cli.pf.h_finish", "Finish", "Fin", "Ende"),
    E("cli.pf.h_slip", "Slip", "Desvío", "Abweichung"),
    E("cli.pf.h_progress", "Progress", "Avance", "Fortschritt"),
    E("cli.pf.h_cost", "Cost", "Costo", "Kosten"),
    E("cli.pf.h_next", "Next milestone", "Próximo hito", "Nächster Meilenstein"),
    E("cli.pf.h_late", "Late", "Atrasadas", "Verspätet"),
    E("cli.pf.h_deps", "Dependencies", "Dependencias", "Abhängigkeiten"),
    E("cli.pf.h_updated", "Updated", "Actualizado", "Aktualisiert"),
    E("cli.pf.finish_all", "Portfolio finish", "Fin de la cartera", "Ende des Portfolios"),
    E("cli.pf.refreshed", "Read at", "Leído a las", "Gelesen um"),
    E("cli.pf.open", "Open plan", "Abrir plan", "Plan öffnen"),
    E("cli.pf.back", "Start screen", "Pantalla de inicio", "Startseite"),
    E("cli.pf.timeline", "Timeline", "Línea de tiempo", "Zeitleiste"),
    E("cli.pf.deps_title", "Dependencies on other plans at risk", "Dependencias de otros planes en riesgo", "Gefährdete Abhängigkeiten zu anderen Plänen"),
    E("cli.pf.no_deps", "None: no plan waits for a late delivery from another.", "Ninguna: ningún plan espera una entrega atrasada de otro.", "Keine: Kein Plan wartet auf eine verspätete Lieferung eines anderen."),
    E("cli.pf.days", "d", "d", "T"),
    E("cli.pf.days_ago", "{n} days ago", "hace {n} días", "vor {n} Tagen"),
    E("cli.pf.baseline", "Baseline finish", "Fin de la línea base", "Ende laut Basisplan"),
    E("cli.pf.today", "Today", "Hoy", "Heute"),
    E("cli.pf.failed", "The portfolio could not be read.", "No se pudo leer la cartera.", "Das Portfolio konnte nicht gelesen werden."),
    E("cli.pf.late_title", "Late tasks", "Tareas atrasadas", "Verspätete Vorgänge"),
    E("cli.pf.owner", "owner:", "dueño:", "Eigentümer:"),
    E("cli.pf.readonly", "Read-only overview: the plans are read from their files every few seconds and never changed here. Click a row for the details; \u{201c}Open plan\u{201d} opens it in the editor.", "Vista de solo lectura: los planes se leen de sus archivos cada pocos segundos y aquí nunca se modifican. Haz clic en una fila para ver los detalles; «Abrir plan» lo abre en el editor.", "Nur-Lese-Ansicht: Die Pläne werden alle paar Sekunden aus ihren Dateien gelesen und hier nie geändert. Klicken Sie auf eine Zeile für Details; „Plan öffnen“ öffnet ihn im Editor."),
    E("cli.pf.empty", "This portfolio has no plans.", "Esta cartera no tiene planes.", "Dieses Portfolio enthält keine Pläne."),
    E("cli.home.pf_new", "New portfolio", "Nueva cartera", "Neues Portfolio"),
    E("cli.home.pf_hint", "See the status of several plans at once: what is off track, at risk or on track. The portfolio reads the plans from their files and never changes them. To include plans from a shared folder, choose that folder as your plans folder.", "Mira el estado de varios planes a la vez: qué está desviado, en riesgo o en plazo. La cartera lee los planes de sus archivos y nunca los modifica. Para incluir planes de una carpeta compartida, elige esa carpeta como carpeta de planes.", "Sehen Sie den Status mehrerer Pläne auf einmal: was kritisch, gefährdet oder im Plan ist. Das Portfolio liest die Pläne aus ihren Dateien und ändert sie nie. Um Pläne aus einem freigegebenen Ordner aufzunehmen, wählen Sie diesen Ordner als Planordner."),
    E("cli.home.pf_name", "Portfolio name", "Nombre de la cartera", "Name des Portfolios"),
    E("cli.home.pf_name_ph", "My projects", "Mis proyectos", "Meine Projekte"),
    E("cli.home.pf_pick", "Plans", "Planes", "Pläne"),
    E("cli.home.pf_create", "Create portfolio", "Crear cartera", "Portfolio erstellen"),
    E("cli.home.pf_badge", "Portfolio · {n} plans", "Cartera · {n} planes", "Portfolio · {n} Pläne"),
    E("cli.home.pf_no_plans", "Create or import a plan first.", "Primero crea o importa un plan.", "Erstellen oder importieren Sie zuerst einen Plan."),
];
