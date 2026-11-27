// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Weekly overview (`week`): the line under each task and the weekly e-mail draft.

use crate::i18n::E;

pub const T: &[E] = &[
    E("week.no_date", "The plan has no status date: say which day is today", "El plan no tiene fecha de estado: indica qué día es hoy", "Der Plan hat kein Statusdatum: Geben Sie an, welcher Tag heute ist"),
    E("week.n.done", "Finished {date}", "Terminada el {date}", "Abgeschlossen am {date}"),
    E("week.n.blocked", "Blocked", "Bloqueada", "Blockiert"),
    E("week.n.finishes", "Finishes {date}", "Termina el {date}", "Endet am {date}"),
    E("week.n.starts", "Starts {date}", "Empieza el {date}", "Beginnt am {date}"),
    E("week.n.waits", "Waits for: {list}", "Espera a: {list}", "Wartet auf: {list}"),
    E("week.n.should_finish", "Should have finished {date}", "Debía terminar el {date}", "Hätte am {date} enden sollen"),
    E("week.n.should_start", "Should have started {date}", "Debía empezar el {date}", "Hätte am {date} beginnen sollen"),
    E("week.n.behind", "Behind plan: {expected} % expected by now", "Atrasada: a estas alturas se esperaba un {expected} %", "Im Verzug: bis jetzt wären {expected} % erwartet"),
    E("week.n.after_baseline", "Finishes after the baseline ({date})", "Termina después de la línea base ({date})", "Endet nach dem Basisplan ({date})"),
    E("week.n.after_deadline", "Finishes after its deadline ({date})", "Termina después de su fecha límite ({date})", "Endet nach seinem Stichtag ({date})"),
    E("week.e.subject", "{plan}: your tasks, week of {week}", "{plan}: tus tareas, semana del {week}", "{plan}: Ihre Vorgänge, Woche vom {week}"),
    E("week.e.subject_owner", "{plan}: tasks you follow, week of {week}", "{plan}: tareas que sigues, semana del {week}", "{plan}: Vorgänge, für die Sie verantwortlich sind, Woche vom {week}"),
    E("week.e.intro_owner", "These are the tasks you are responsible for in \"{plan}\" for the week of {week} and the coming weeks, with who does each one [in brackets].", "Estas son las tareas de las que eres responsable en «{plan}» la semana del {week} y las siguientes, con quién hace cada una [entre corchetes].", "das sind die Vorgänge, für die Sie in „{plan}“ in der Woche vom {week} und den folgenden verantwortlich sind, mit der ausführenden Person [in Klammern]."),
    E("week.e.hello", "Hello {name},", "Hola, {name}:", "Hallo {name},"),
    E("week.e.intro", "Here is what you have in \"{plan}\" for the week of {week} and the coming weeks.", "Esto es lo que tienes en «{plan}» la semana del {week} y las siguientes.", "das steht für Sie in „{plan}“ in der Woche vom {week} und den folgenden an."),
    E("week.e.late", "Late", "Atrasadas", "Verspätet"),
    E("week.e.blocked", "Blocked", "Bloqueadas", "Blockiert"),
    E("week.e.in_progress", "In progress", "En curso", "In Arbeit"),
    E("week.e.this_week", "Starting this week", "Empiezan esta semana", "Beginnen diese Woche"),
    E("week.e.next", "Coming up", "Próximas", "Demnächst"),
    E("week.e.done", "Finished", "Terminadas", "Abgeschlossen"),
    E("week.e.reply", "If something has changed (progress, a new date, a problem), please reply to this message.", "Si algo cambió (avance, una fecha nueva, un problema), responde a este mensaje.", "Wenn sich etwas geändert hat (Fortschritt, ein neuer Termin, ein Problem), antworten Sie bitte auf diese Nachricht."),
];
