// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! CLI help, one entry per command group. In English and German with English options;
//! in Spanish with Spanish options (both forms always work).

use hitos_core::i18n::E;

pub const T: &[E] = &[
    E("cli.usage.costs",
r#"Costs by period (what falls in each day, week or month; running totals and baseline: the S curve):
  hitos costs <plan.hitos> [--step day|week|month] [--from YYYY-MM-DD] [--to YYYY-MM-DD] [--json|--csv]"#,
r#"Costos por periodo (lo que cae en cada día, semana o mes; acumulado y línea base: la curva S):
  hitos costs <plan.hitos> [--paso day|week|month] [--desde AAAA-MM-DD] [--hasta AAAA-MM-DD] [--json|--csv]"#,
r#"Kosten pro Zeitraum (was auf jeden Tag, jede Woche oder jeden Monat fällt; kumuliert und Basisplan: die S-Kurve):
  hitos costs <plan.hitos> [--step day|week|month] [--from JJJJ-MM-TT] [--to JJJJ-MM-TT] [--json|--csv]"#),
    E("cli.usage.week",
r#"Week (what each person has this week and the next ones, with a status per task):
  hitos week <plan.hitos> [--date YYYY-MM-DD] [--weeks 2] [--person <resource>] [--json] [--eml <folder> [--for responsible|resource]]
        (--date: today if the plan has no status date; --eml: one e-mail draft per responsible person, or per resource
         with --for resource; nothing is sent)"#,
r#"Semana (lo que tiene cada persona esta semana y las siguientes, con el estado de cada tarea):
  hitos week <plan.hitos> [--fecha AAAA-MM-DD] [--semanas 2] [--persona <recurso>] [--json] [--eml <carpeta> [--para responsable|recurso]]
        (--fecha: hoy si el plan no tiene fecha de estado; --eml: un borrador de correo por responsable, o por recurso
         con --para recurso; no se envía nada)"#,
r#"Woche (was jede Person diese und die nächsten Wochen hat, mit dem Status jedes Vorgangs):
  hitos week <plan.hitos> [--date JJJJ-MM-TT] [--weeks 2] [--person <Ressource>] [--json] [--eml <Ordner> [--for responsible|resource]]
        (--date: heute, wenn der Plan kein Statusdatum hat; --eml: ein E-Mail-Entwurf pro Verantwortlichem oder, mit
         --for resource, pro Ressource; nichts wird gesendet)"#),
    E("cli.usage.review",
"Usage: hitos review <plan.hitos> [--json] [--only structure,schedule,resources,tracking] [--min error|warning|info]",
"Uso: hitos review <plan.hitos> [--json] [--solo estructura,programacion,recursos,seguimiento] [--min error|aviso|nota]",
"Verwendung: hitos review <plan.hitos> [--json] [--only struktur,terminplan,ressourcen,überwachung] [--min fehler|warnung|hinweis]"),
    E("cli.usage.main",
r#"Usage (global option: --lang en|es|de; otherwise HITOS_LANG or the system language):
  hitos validate <plan.hitos> [--json]
  hitos schedule <plan.hitos> [-o output.hitos] [--json] [--progress retained|override] [--critical-slack P2D]
  hitos explain <plan.hitos> <id> [--json]
  hitos impact <plan.hitos> <id> --delay <P5D> [--json]
  hitos review <plan.hitos> [--json] [--only structure,schedule,resources,tracking] [--min error|warning|info]
        (plan review: logic, constraints, lags, deadlines, slack, resources and progress; thresholds in project.review)
  hitos export-html <plan.hitos> -o <plan.html> [--wasm hitos.wasm] [--before before.hitos] [--artifact]
  hitos share <plan.hitos> -o <copy.hitos> [--without costs,progress,…] [--keep notes,…] [--all] [--html [--wasm hitos.wasm]] [--json]
        (a copy to share without sensitive data; by default it removes costs, emails, company, notes, triggers and extensions;
         other categories: baselines, progress, resources)
  hitos convert <plan.xml> -o <plan.hitos> [--json]     (MSPDI, the MS Project XML)
  hitos compare <plan.hitos> [--all] [--json]           (against the MS Project dates)
  hitos events <before.hitos> <after.hitos> [--json]
  hitos trigger test <before.hitos> <after.hitos> [--json]   (simulation: sends or changes nothing)
  hitos trigger list|activate|pause <plan.hitos> [<id>] [--by name] [--state folder]
  hitos run <plan.hitos> [--dry-run] [--retry-now] [--state folder]   (one pass of the local runtime)
  hitos runs <plan.hitos> [--json] [--state folder]
  hitos approve|reject <plan.hitos> <run> [--by name] [--state folder]"#,
r#"Uso (opción global: --lang en|es|de; si no, HITOS_LANG o el idioma del sistema):
  hitos validate <plan.hitos> [--json]
  hitos schedule <plan.hitos> [-o salida.hitos] [--json] [--avance retained|override] [--holgura-critica P2D]
  hitos explain <plan.hitos> <id> [--json]
  hitos impact <plan.hitos> <id> --delay <P5D> [--json]
  hitos review <plan.hitos> [--json] [--solo estructura,programacion,recursos,seguimiento] [--min error|aviso|nota]
        (revisión del plan: lógica, restricciones, posposiciones, fechas límite, holguras, recursos y avance; umbrales en project.review)
  hitos export-html <plan.hitos> -o <plan.html> [--wasm hitos.wasm] [--antes antes.hitos] [--artifact]
  hitos share <plan.hitos> -o <copia.hitos> [--sin costos,avance,…] [--mantener notas,…] [--todo] [--html [--wasm hitos.wasm]] [--json]
        (copia para compartir sin datos sensibles; por defecto quita costos, emails, empresa, notas, triggers y extensiones;
         otras categorías: lineas-base, avance, recursos)
  hitos convert <plan.xml> -o <plan.hitos> [--json]     (MSPDI, el XML de MS Project)
  hitos compare <plan.hitos> [--todo] [--json]          (contra las fechas de MS Project)
  hitos events <antes.hitos> <despues.hitos> [--json]
  hitos trigger test <antes.hitos> <despues.hitos> [--json]   (simulación: no envía ni modifica nada)
  hitos trigger list|activate|pause <plan.hitos> [<id>] [--by nombre] [--state carpeta]
  hitos run <plan.hitos> [--dry-run] [--retry-now] [--state carpeta]   (una pasada del runtime local)
  hitos runs <plan.hitos> [--json] [--state carpeta]
  hitos approve|reject <plan.hitos> <ejecución> [--by nombre] [--state carpeta]"#,
r#"Verwendung (globale Option: --lang en|es|de; sonst HITOS_LANG oder die Systemsprache):
  hitos validate <plan.hitos> [--json]
  hitos schedule <plan.hitos> [-o ausgabe.hitos] [--json] [--progress retained|override] [--critical-slack P2D]
  hitos explain <plan.hitos> <id> [--json]
  hitos impact <plan.hitos> <id> --delay <P5D> [--json]
  hitos review <plan.hitos> [--json] [--only struktur,terminplan,ressourcen,überwachung] [--min fehler|warnung|hinweis]
        (Planprüfung: Logik, Einschränkungen, Zeitabstände, Stichtage, Puffer, Ressourcen und Fortschritt; Grenzwerte in project.review)
  hitos export-html <plan.hitos> -o <plan.html> [--wasm hitos.wasm] [--before vorher.hitos] [--artifact]
  hitos share <plan.hitos> -o <kopie.hitos> [--without costs,progress,…] [--keep notes,…] [--all] [--html [--wasm hitos.wasm]] [--json]
        (Kopie zum Weitergeben ohne vertrauliche Daten; standardmäßig ohne Kosten, E-Mails, Firma, Notizen, Trigger und Erweiterungen;
         weitere Kategorien: baselines, progress, resources; deutsche Namen wie kosten oder notizen gehen auch)
  hitos convert <plan.xml> -o <plan.hitos> [--json]     (MSPDI, das XML von MS Project)
  hitos compare <plan.hitos> [--all] [--json]           (gegen die Termine aus MS Project)
  hitos events <vorher.hitos> <nachher.hitos> [--json]
  hitos trigger test <vorher.hitos> <nachher.hitos> [--json]   (Simulation: sendet und ändert nichts)
  hitos trigger list|activate|pause <plan.hitos> [<id>] [--by name] [--state ordner]
  hitos run <plan.hitos> [--dry-run] [--retry-now] [--state ordner]   (ein Durchlauf der lokalen Laufzeit)
  hitos runs <plan.hitos> [--json] [--state ordner]
  hitos approve|reject <plan.hitos> <ausführung> [--by name] [--state ordner]"#),

    E("cli.usage.edit",
r#"Create and edit (every change can be undone):
  hitos new <plan.hitos> --name "Site" --start 2027-01-11 [--calendar lun-vie-8-17] [--currency EUR] [--from template.hitos]
  hitos show <plan.hitos> [--level 2] [--costs]
  hitos serve <plan.hitos> [--open] [--port 7311] [--triggers]   (opens the plan in the browser; every edit is saved)
  hitos ask <plan.hitos> "question" [--agent alias] [--role reviewer]   (asks an agent now; its proposals go to the inbox)
  hitos start [folder]   (start page in the browser: new plan, my plans, import from MS Project; also by double-clicking hitos.exe)
  hitos upgrade   (after installing a new version: brings this computer's settings up to date; the installer runs it)
  hitos check-updates   (asks hitos.org whether there is a newer version)
  hitos add <plan.hitos> task|milestone|summary "Name" [--duration 3d] [--under ID] [--after ID] [--pred "T2FS+2d; T3SS"] [--succ "T5"]
            [--resources "ana[50%]; fitters"] [--id ID] [--fixed-cost 500] [--deadline YYYY-MM-DD] [--class payment]
  hitos set <plan.hitos> <id> [--name ..] [--duration 3d|+2d] [--pred "T1FS+2d; T3SS-1d"] [--succ "T5SS"] [--constraint "SNET 2027-03-10"|ASAP|ALAP]
            [--start 2027-03-10|-] [--finish 2027-03-12] [--remaining 3d|+2d]
            [--deadline ..|-] [--calendar ..|-] [--class ..|-] [--fixed-cost N] [--note ..]
            (--start: not started, "Start No Earlier Than"; started, actual start. --finish: not started, duration;
             started, remaining duration; finished, actual finish. Dates 10/03/2027, 10/03/27 or 2027-03-10 [14:00])
  hitos remove <plan.hitos> <id> [--cascade]        hitos indent|outdent <plan.hitos> <id>
  hitos move <plan.hitos> <id> (--after ID | --before ID | --under ID)
  hitos link <plan.hitos> <from> <to> [--type FS|SS|FF|SF] [--lag 2d|-1d|50%|0] [--strength hard|preferred|info]
            (if the link already exists, only what you specify changes; -1d = lead, 0 removes the lag)
  hitos unlink <plan.hitos> <from> <to>
  hitos progress <plan.hitos> <id> [--pct 60] [--remaining 6d|+2d] [--start DATE|-] [--finish DATE|-]
            (--remaining +2d: "we need 2 more days"; the dates are actuals; - clears them)
  hitos progress <plan.hitos> --status-date YYYY-MM-DD [--up-to-date]   (--up-to-date: work scheduled up to that date is marked done)
  hitos resource add <plan.hitos> <id> --name "Ana" [--type work|material|cost] [--external] [--company ..] [--group ..] [--email ..]
            [--rate 48] [--per-use 100] [--per-unit 92] [--unit m3] [--capacity 100%] [--calendar ..]
  hitos resource set <plan.hitos> <id> [--name ..] [--calendar ..|-] [--capacity 50%] [--rate 48] [--external|--internal] [--group ..] [--email ..]
  hitos resource absence <plan.hitos> <id> --from DATE [--to DATE] [--hours 08:00-12:00] [--name Vacation]
  hitos resource availability <plan.hitos> <id> [--from DATE] [--to DATE] --capacity 50% | --clear
  hitos resource list|remove <plan.hitos> [<id>]
  hitos assign <plan.hitos> <task> <resource> [--units 50%] [--quantity 12.5] [--amount 300]
  hitos unassign <plan.hitos> <task> <resource>
  hitos calendar list|show <plan.hitos> [<calendar>]   hitos calendar add <plan.hitos> <preset>
  hitos calendar new <plan.hitos> <id> [--name ..] [--base CAL | --preset lun-vie-8-17]
  hitos calendar set <plan.hitos> <cal> [--days mon-fri] [--hours 08:00-12:00,13:00-17:00] [--hours-per-day 8] [--base CAL] [--name ..]
            [--day fri --hours 08:00-14:00] [--day sat --nonworking] [--day fri --hours -]   (- goes back to the general hours)
  hitos calendar default|remove <plan.hitos> <cal>
  hitos calendar exception <plan.hitos> <cal> --date DATE [--to DATE] [--hours 08:00-12:00] [--yearly] [--name ..]
  hitos calendar remove-exception <plan.hitos> <cal> (--date DATE | --name ..)
  hitos calendar import-ics <plan.hitos> <cal> holidays.ics
  hitos baseline <plan.hitos> [--id BL0] [--name ..] [--only T1,T2] | --active BL1 | --compare BL0 BL1
  hitos level <plan.hitos> [--clear]
  hitos trigger recipes                              hitos trigger remove <plan.hitos> <id>
  hitos trigger add <plan.hitos> --recipe milestone-moves [--days 3] [--class payment] [--task ID]
            (--notify ALIAS [--to recipient] | --api ALIAS | --agent ALIAS | --program ALIAS | --publish ALIAS)…
  hitos trigger add <plan.hitos> --recipe review-plan|weekly-summary --agent ALIAS [--days 3] [--notify ALIAS [--to recipient]]
            (AI review of the whole plan: one trigger per event — finish moves, status date changes, deadline at risk, start overdue;
             --days filters finish moves; the report is sent by --notify/--api/--publish)
  hitos apply <plan.hitos> changes.json [--dry-run]  hitos undo|redo <plan.hitos> [--force]   hitos history <plan.hitos>
  (Every command that changes the plan accepts --dry-run.)"#,
r#"Crear y editar (cada cambio se puede deshacer):
  hitos new <plan.hitos> --nombre "Obra" --inicio 2027-01-11 [--calendario lun-vie-8-17] [--moneda EUR] [--desde plantilla.hitos]
  hitos show <plan.hitos> [--nivel 2] [--costos]
  hitos serve <plan.hitos> [--abrir] [--puerto 7311] [--triggers]   (abre el plan en el navegador; cada edición se guarda)
  hitos ask <plan.hitos> "pregunta" [--agente alias] [--rol reviewer]   (pide algo a un agente ahora; sus propuestas van a la bandeja)
  hitos inicio [carpeta]   (pantalla de inicio en el navegador: plan nuevo, mis planes, importar de MS Project; también con doble clic en hitos.exe)
  hitos upgrade   (tras instalar una versión nueva: pone al día la configuración de este equipo; lo ejecuta el instalador)
  hitos check-updates   (pregunta a hitos.org si hay una versión más nueva)
  hitos add <plan.hitos> tarea|hito|resumen "Nombre" [--duracion 3d] [--bajo ID] [--despues ID] [--pred "T2FS+2d; T3SS"] [--succ "T5"]
            [--recursos "ana[50%]; montajes"] [--id ID] [--costo-fijo 500] [--fecha-limite AAAA-MM-DD] [--clase payment]
  hitos set <plan.hitos> <id> [--nombre ..] [--duracion 3d|+2d] [--pred "T1FS+2d; T3SS-1d"] [--succ "T5SS"] [--restriccion "SNET 10/03/2027"|ASAP|ALAP]
            [--inicio 10/03/2027|-] [--fin 12/03/2027] [--restante 3d|+2d]
            [--fecha-limite ..|-] [--calendario ..|-] [--clase ..|-] [--costo-fijo N] [--nota ..]
            (--inicio: sin empezar, «no comenzar antes del»; empezada, inicio real. --fin: sin empezar, duración;
             empezada, duración restante; terminada, fin real. Fechas 10/03/2027, 10/03/27 o 2027-03-10 [14:00])
  hitos remove <plan.hitos> <id> [--cascada]        hitos indent|outdent <plan.hitos> <id>
  hitos move <plan.hitos> <id> (--despues ID | --antes ID | --bajo ID)
  hitos link <plan.hitos> <desde> <hasta> [--tipo FS|SS|FF|SF] [--desfase 2d|-1d|50%|0] [--fuerza hard|preferred|info]
            (si la relación ya existe, cambia solo lo indicado; -1d = adelanto, 0 quita el desfase)
  hitos unlink <plan.hitos> <desde> <hasta>
  hitos progress <plan.hitos> <id> [--pct 60] [--falta 6d|+2d] [--inicio FECHA|-] [--fin FECHA|-]
            (--falta +2d: «necesitamos 2 días más»; las fechas son reales; - las borra)
  hitos progress <plan.hitos> --estado AAAA-MM-DD [--al-dia]   (--al-dia: lo previsto hasta esa fecha se da por hecho)
  hitos resource add <plan.hitos> <id> --nombre "Ana" [--tipo work|material|cost] [--externo] [--empresa ..] [--grupo ..] [--email ..]
            [--tarifa 48] [--por-uso 100] [--por-unidad 92] [--unidad m3] [--capacidad 100%] [--calendario ..]
  hitos resource set <plan.hitos> <id> [--nombre ..] [--calendario ..|-] [--capacidad 50%] [--tarifa 48] [--externo|--propio] [--grupo ..] [--email ..]
  hitos resource ausencia <plan.hitos> <id> --desde FECHA [--hasta FECHA] [--horario 08:00-12:00] [--nombre Vacaciones]
  hitos resource disponible <plan.hitos> <id> [--desde FECHA] [--hasta FECHA] --capacidad 50% | --quitar
  hitos resource list|remove <plan.hitos> [<id>]
  hitos assign <plan.hitos> <tarea> <recurso> [--unidades 50%] [--cantidad 12.5] [--importe 300]
  hitos unassign <plan.hitos> <tarea> <recurso>
  hitos calendar list|show <plan.hitos> [<calendario>]   hitos calendar add <plan.hitos> <predefinido>
  hitos calendar new <plan.hitos> <id> [--nombre ..] [--base CAL | --preset lun-vie-8-17]
  hitos calendar set <plan.hitos> <cal> [--dias lun-vie] [--horario 08:00-12:00,13:00-17:00] [--horas-dia 8] [--base CAL] [--nombre ..]
            [--dia vie --horario 08:00-14:00] [--dia sab --libre] [--dia vie --horario -]   (- vuelve al horario general)
  hitos calendar default|remove <plan.hitos> <cal>
  hitos calendar exception <plan.hitos> <cal> --fecha FECHA [--hasta FECHA] [--horario 08:00-12:00] [--anual] [--nombre ..]
  hitos calendar remove-exception <plan.hitos> <cal> (--fecha FECHA | --nombre ..)
  hitos calendar import-ics <plan.hitos> <cal> festivos.ics
  hitos baseline <plan.hitos> [--id BL0] [--nombre ..] [--solo T1,T2] | --activa BL1 | --comparar BL0 BL1
  hitos level <plan.hitos> [--quitar]
  hitos trigger recipes                              hitos trigger remove <plan.hitos> <id>
  hitos trigger add <plan.hitos> --receta hito-se-mueve [--dias 3] [--clase payment] [--tarea ID]
            (--avisar ALIAS [--para destinatario] | --api ALIAS | --agente ALIAS | --programa ALIAS | --publicar ALIAS)…
  hitos trigger add <plan.hitos> --receta revisar-plan|resumen-semanal --agente ALIAS [--dias 3] [--avisar ALIAS [--para destinatario]]
            (revisión del plan entero con IA: un trigger por evento — se mueve el fin, cambia la fecha de estado, fecha límite en riesgo,
             inicio vencido; --dias filtra los movimientos del fin; el informe sale por --avisar/--api/--publicar)
  hitos apply <plan.hitos> cambios.json [--dry-run]  hitos undo|redo <plan.hitos> [--force]   hitos history <plan.hitos>
  (Todos los comandos que cambian el plan aceptan --dry-run.)"#,
r#"Anlegen und bearbeiten (jede Änderung lässt sich rückgängig machen):
  hitos new <plan.hitos> --name "Baustelle" --start 2027-01-11 [--calendar lun-vie-8-17] [--currency EUR] [--from vorlage.hitos]
  hitos show <plan.hitos> [--level 2] [--costs]
  hitos serve <plan.hitos> [--open] [--port 7311] [--triggers]   (öffnet den Plan im Browser; jede Bearbeitung wird gespeichert)
  hitos ask <plan.hitos> "Frage" [--agent alias] [--role reviewer]   (fragt jetzt einen Agenten; seine Vorschläge gehen in den Eingang)
  hitos start [Ordner]   (Startseite im Browser: neuer Plan, meine Pläne, Import aus MS Project; auch per Doppelklick auf hitos.exe)
  hitos upgrade   (nach der Installation einer neuen Version: bringt die Einstellungen dieses Rechners auf den neuesten Stand; das Installationsprogramm führt es aus)
  hitos check-updates   (fragt hitos.org, ob es eine neuere Version gibt)
  hitos add <plan.hitos> Vorgang|Meilenstein|Sammelvorgang "Name" [--duration 3d] [--under ID] [--after ID] [--pred "T2FS+2d; T3SS"] [--succ "T5"]
            [--resources "ana[50%]; monteure"] [--id ID] [--fixed-cost 500] [--deadline JJJJ-MM-TT] [--class payment]
            (task|milestone|summary geht auch)
  hitos set <plan.hitos> <id> [--name ..] [--duration 3T|+2T] [--pred "T1FS+2d; T3SS-1d"] [--succ "T5SS"] [--constraint "SNET 10.03.2027"|ASAP|ALAP]
            [--start 10.03.2027|-] [--finish 12.03.2027] [--remaining 3T|+2T]
            [--deadline ..|-] [--calendar ..|-] [--class ..|-] [--fixed-cost N] [--note ..]
            (--start: nicht begonnen, Einschränkung „Anfang nicht früher als“; begonnen, Ist-Anfang. --finish: nicht begonnen,
             Dauer; begonnen, verbleibende Dauer; abgeschlossen, Ist-Ende. Datum 10.03.2027, 10.03.27 oder 2027-03-10 [14:00])
  hitos remove <plan.hitos> <id> [--cascade]        hitos indent|outdent <plan.hitos> <id>
  hitos move <plan.hitos> <id> (--after ID | --before ID | --under ID)
  hitos link <plan.hitos> <von> <nach> [--type FS|SS|FF|SF] [--lag 2d|-1d|50%|0] [--strength hard|preferred|info]
            (besteht die Beziehung schon, ändert sich nur das Angegebene; -1d = Überlappung, 0 entfernt den Zeitabstand)
  hitos unlink <plan.hitos> <von> <nach>
  hitos progress <plan.hitos> <id> [--pct 60] [--remaining 6T|+2T] [--start DATUM|-] [--finish DATUM|-]
            (--remaining +2T: „wir brauchen 2 Tage mehr“; die Termine sind Ist-Termine; - löscht sie)
  hitos progress <plan.hitos> --status-date JJJJ-MM-TT [--up-to-date]   (--up-to-date: bis zu diesem Datum Geplantes gilt als erledigt)
  hitos resource add <plan.hitos> <id> --name "Ana" [--type work|material|cost] [--external] [--company ..] [--group ..] [--email ..]
            [--rate 48] [--per-use 100] [--per-unit 92] [--unit m3] [--capacity 100%] [--calendar ..]
  hitos resource set <plan.hitos> <id> [--name ..] [--calendar ..|-] [--capacity 50%] [--rate 48] [--external|--internal] [--group ..] [--email ..]
  hitos resource absence <plan.hitos> <id> --from DATUM [--to DATUM] [--hours 08:00-12:00] [--name Urlaub]
  hitos resource availability <plan.hitos> <id> [--from DATUM] [--to DATUM] --capacity 50% | --clear
  hitos resource list|remove <plan.hitos> [<id>]
  hitos assign <plan.hitos> <vorgang> <ressource> [--units 50%] [--quantity 12.5] [--amount 300]
  hitos unassign <plan.hitos> <vorgang> <ressource>
  hitos calendar list|show <plan.hitos> [<kalender>]   hitos calendar add <plan.hitos> <vordefiniert>
  hitos calendar new <plan.hitos> <id> [--name ..] [--base KAL | --preset lun-vie-8-17]
  hitos calendar set <plan.hitos> <kal> [--days Mo-Fr] [--hours 08:00-12:00,13:00-17:00] [--hours-per-day 8] [--base KAL] [--name ..]
            [--day Fr --hours 08:00-14:00] [--day Sa --nonworking] [--day Fr --hours -]   (- zurück zur allgemeinen Arbeitszeit)
  hitos calendar default|remove <plan.hitos> <kal>
  hitos calendar exception <plan.hitos> <kal> --date DATUM [--to DATUM] [--hours 08:00-12:00] [--yearly] [--name ..]
  hitos calendar remove-exception <plan.hitos> <kal> (--date DATUM | --name ..)
  hitos calendar import-ics <plan.hitos> <kal> feiertage.ics
  hitos baseline <plan.hitos> [--id BL0] [--name ..] [--only T1,T2] | --active BL1 | --compare BL0 BL1
  hitos level <plan.hitos> [--clear]
  hitos trigger recipes                              hitos trigger remove <plan.hitos> <id>
  hitos trigger add <plan.hitos> --recipe milestone-moves [--days 3] [--class payment] [--task ID]
            (--notify ALIAS [--to empfänger] | --api ALIAS | --agent ALIAS | --program ALIAS | --publish ALIAS)…
  hitos trigger add <plan.hitos> --recipe review-plan|weekly-summary --agent ALIAS [--days 3] [--notify ALIAS [--to empfänger]]
            (KI-Prüfung des ganzen Plans: ein Trigger je Ereignis — Ende verschiebt sich, Statusdatum ändert sich, Stichtag gefährdet,
             Anfang überfällig; --days filtert Verschiebungen des Endes; der Bericht geht über --notify/--api/--publish)
  hitos apply <plan.hitos> aenderungen.json [--dry-run]  hitos undo|redo <plan.hitos> [--force]   hitos history <plan.hitos>
  (Alle Befehle, die den Plan ändern, akzeptieren --dry-run.)"#),

    E("cli.usage.import",
r#"  hitos convert <plan.mpp> -o <plan.hitos> [--json]     (.mpp, .mpt, .mpx or .xer via MPXJ; requires Python, mpxj and Java)
  hitos convert <plan.xlsx|plan.csv> -o <plan.hitos> [--start YYYY-MM-DD] [--calendar lun-vie-8-17] [--name text] [--sheet Name]
  hitos convert <plan.hitos> -o <plan.xml> [--json]     (MSPDI to open in MS Project)
  hitos convert <source> -o <plan.hitos> --pool <pool.hitos-pool> [--interactive | --propose-map map.json | --map map.json]
  hitos progress-import <plan.hitos> <progress.xlsx|progress.csv> [--sheet Name] [--dry-run]   (columns id, %, remaining, actual start, actual finish)
  hitos pool new <pool.hitos-pool>
  hitos pool list <pool.hitos-pool> [--json]
  hitos resources match <plan.hitos> --pool <pool.hitos-pool> [--interactive | --propose-map map.json | --map map.json] [--dry-run]"#,
r#"  hitos convert <plan.mpp> -o <plan.hitos> [--json]     (.mpp, .mpt, .mpx o .xer vía MPXJ; requiere Python, mpxj y Java)
  hitos convert <plan.xlsx|plan.csv> -o <plan.hitos> [--inicio AAAA-MM-DD] [--calendario lun-vie-8-17] [--nombre texto] [--hoja Nombre]
  hitos convert <plan.hitos> -o <plan.xml> [--json]     (MSPDI para abrir en MS Project)
  hitos convert <origen> -o <plan.hitos> --pool <fondo.hitos-pool> [--interactivo | --proponer-mapa mapa.json | --mapa mapa.json]
  hitos progress-import <plan.hitos> <avance.xlsx|avance.csv> [--hoja Nombre] [--dry-run]   (columnas id, %, falta, inicio real, fin real)
  hitos pool new <fondo.hitos-pool>
  hitos pool list <fondo.hitos-pool> [--json]
  hitos resources match <plan.hitos> --pool <fondo.hitos-pool> [--interactivo | --proponer-mapa mapa.json | --mapa mapa.json] [--dry-run]"#,
r#"  hitos convert <plan.mpp> -o <plan.hitos> [--json]     (.mpp, .mpt, .mpx oder .xer über MPXJ; benötigt Python, mpxj und Java)
  hitos convert <plan.xlsx|plan.csv> -o <plan.hitos> [--start JJJJ-MM-TT] [--calendar lun-vie-8-17] [--name text] [--sheet Name]
  hitos convert <plan.hitos> -o <plan.xml> [--json]     (MSPDI zum Öffnen in MS Project)
  hitos convert <quelle> -o <plan.hitos> --pool <pool.hitos-pool> [--interactive | --propose-map map.json | --map map.json]
  hitos progress-import <plan.hitos> <fortschritt.xlsx|fortschritt.csv> [--sheet Name] [--dry-run]   (Spalten ID, %, Restdauer, Ist-Anfang, Ist-Ende)
  hitos pool new <pool.hitos-pool>
  hitos pool list <pool.hitos-pool> [--json]
  hitos resources match <plan.hitos> --pool <pool.hitos-pool> [--interactive | --propose-map map.json | --map map.json] [--dry-run]"#),

    E("cli.usage.multi",
r#"  hitos program new <program.hitos> --name text --start YYYY-MM-DD [--id id]
  hitos program add <program.hitos> <plan.hitos> [--id north]
  hitos program link <program.hitos> <north:M3> <south:E1> [--type FS] [--lag 2d]
  hitos program schedule <program.hitos> [-o combined.hitos] [--json]
  hitos program export-html <program.hitos> -o <program.html> [--wasm hitos.wasm]
  hitos insert <target.hitos> <other.hitos> [--under ID] [--prefix X.] [--dry-run]
  hitos ref add <plan.hitos> <other.hitos> [--name short] [--manual]   (see another plan inside this one, read-only)
  hitos ref list|refresh <plan.hitos> [short]
  hitos ref remove <plan.hitos> <short>
  hitos publish <plan.hitos> [<task> [--key k] [--delivers | --needs] [--clear]] [--suggest]
  hitos link <plan.hitos> <short#key> <task>   (or <task> <short#key>)
  hitos owner <plan.hitos> [name] [--clear]   (whoever is not the owner opens it read-only)
  hitos user ["Your Name"]   (your name on this computer)
  hitos requests <plan.hitos> [accept|reject|unlink|keep <n>]   (link requests from other plans)"#,
r#"  hitos program new <programa.hitos> --nombre texto --inicio AAAA-MM-DD [--id id]
  hitos program add <programa.hitos> <plan.hitos> [--id norte]
  hitos program link <programa.hitos> <norte:M3> <sur:E1> [--tipo FS] [--desfase 2d]
  hitos program schedule <programa.hitos> [-o combinado.hitos] [--json]
  hitos program export-html <programa.hitos> -o <programa.html> [--wasm hitos.wasm]
  hitos insert <destino.hitos> <otro.hitos> [--bajo ID] [--prefijo X.] [--dry-run]
  hitos ref add <plan.hitos> <otro.hitos> [--nombre corto] [--manual]   (ver otro plan dentro de este, en solo lectura)
  hitos ref list|refresh <plan.hitos> [corto]
  hitos ref remove <plan.hitos> <corto>
  hitos publish <plan.hitos> [<tarea> [--clave k] [--entrega | --necesita] [--quitar]] [--sugerir]
  hitos link <plan.hitos> <corto#clave> <tarea>   (o <tarea> <corto#clave>)
  hitos owner <plan.hitos> [nombre] [--quitar]   (quien no es el dueño lo abre en solo lectura)
  hitos user ["Tu Nombre"]   (tu nombre en este equipo)
  hitos requests <plan.hitos> [accept|reject|unlink|keep <n>]   (solicitudes de vínculo de otros planes)"#,
r#"  hitos program new <programm.hitos> --name text --start JJJJ-MM-TT [--id id]
  hitos program add <programm.hitos> <plan.hitos> [--id nord]
  hitos program link <programm.hitos> <nord:M3> <sued:E1> [--type FS] [--lag 2d]
  hitos program schedule <programm.hitos> [-o kombiniert.hitos] [--json]
  hitos program export-html <programm.hitos> -o <programm.html> [--wasm hitos.wasm]
  hitos insert <ziel.hitos> <anderer.hitos> [--under ID] [--prefix X.] [--dry-run]
  hitos ref add <plan.hitos> <anderer.hitos> [--name kurz] [--manual]   (anderen Plan schreibgeschützt in diesem anzeigen)
  hitos ref list|refresh <plan.hitos> [kurz]
  hitos ref remove <plan.hitos> <kurz>
  hitos publish <plan.hitos> [<vorgang> [--key k] [--delivers | --needs] [--clear]] [--suggest]
  hitos link <plan.hitos> <kurz#schlüssel> <vorgang>   (oder <vorgang> <kurz#schlüssel>)
  hitos owner <plan.hitos> [name] [--clear]   (wer nicht Eigentümer ist, öffnet ihn schreibgeschützt)
  hitos user ["Ihr Name"]   (Ihr Name auf diesem Computer)
  hitos requests <plan.hitos> [accept|reject|unlink|keep <n>]   (Verknüpfungsanfragen anderer Pläne)"#),

    E("cli.usage.agents",
r#"  hitos mcp <plan.hitos> [--task ID] [--http 127.0.0.1:PORT] [--token T] [--state folder]   (MCP server; stdio without --http)
  hitos proposals list|show|accept|reject <plan.hitos> [<n>] [--by name] [--reason text] [--dry-run] [--json] [--state folder]
  hitos proposals report <plan.hitos> [<task>|latest] [--json] [--state folder]   (report of a reviewer agent and its proposals)"#,
r#"  hitos mcp <plan.hitos> [--tarea ID] [--http 127.0.0.1:PUERTO] [--token T] [--state carpeta]   (servidor MCP; stdio si no hay --http)
  hitos proposals list|show|accept|reject <plan.hitos> [<n>] [--by nombre] [--motivo texto] [--dry-run] [--json] [--state carpeta]
  hitos proposals report <plan.hitos> [<tarea>|latest] [--json] [--state carpeta]   (informe de un agente revisor y sus propuestas)"#,
r#"  hitos mcp <plan.hitos> [--task ID] [--http 127.0.0.1:PORT] [--token T] [--state ordner]   (MCP-Server; stdio ohne --http)
  hitos proposals list|show|accept|reject <plan.hitos> [<n>] [--by name] [--reason text] [--dry-run] [--json] [--state ordner]
  hitos proposals report <plan.hitos> [<aufgabe>|latest] [--json] [--state ordner]   (Bericht eines Prüfagenten und seine Vorschläge)"#),

    E("cli.usage.query",
r#"Queries (read-only, SQLite SQL over the calculated plan):
  hitos query <plan.hitos> "SELECT …" [--json|--csv] [--before other.hitos] [--impact ID=P5D]
  hitos query <plan.hitos> --tables        (schema: tables, columns and what each one holds)
    A single SELECT or WITH statement; it never changes the plan. "-" instead of the query reads it from standard input.
    Scheduling functions are queried as tables: SELECT * FROM downstream WHERE item_id = 'T19'
    (critical_path, upstream, downstream, drivers; events with --before; impact with --impact).
    Examples:
      Critical tasks of a phase with their cost:
        hitos query plan.hitos "SELECT i.id, i.name, c.start, c.finish, c.cost FROM items i JOIN computed c ON c.item_id = i.id
          WHERE c.critical AND i.parent = 'T2' ORDER BY c.start"
      Payment milestones and their variance against the baseline:
        hitos query plan.hitos "SELECT i.id, i.name, c.finish, c.baseline_finish, c.finish_variance_days FROM items i
          JOIN computed c ON c.item_id = i.id WHERE i.type = 'milestone' AND i.class = 'payment'"
      Overallocated resources:
        hitos query plan.hitos "SELECT name, peak_percent, overallocated_days FROM resources WHERE overallocated_days > 0
          ORDER BY peak_percent DESC""#,
r#"Consultas (solo lectura, SQL de SQLite sobre el plan calculado):
  hitos query <plan.hitos> "SELECT …" [--json|--csv] [--antes otro.hitos] [--impacto ID=P5D]
  hitos query <plan.hitos> --tablas        (esquema: tablas, columnas y qué contiene cada una)
    Una sola sentencia SELECT o WITH; nunca modifica el plan. "-" en lugar de la consulta la lee de la entrada.
    Las funciones de planificación se consultan como tablas: SELECT * FROM downstream WHERE item_id = 'T19'
    (critical_path, upstream, downstream, drivers; events con --antes; impact con --impacto).
    Ejemplos:
      Tareas críticas de una fase con su costo:
        hitos query plan.hitos "SELECT i.id, i.name, c.start, c.finish, c.cost FROM items i JOIN computed c ON c.item_id = i.id
          WHERE c.critical AND i.parent = 'T2' ORDER BY c.start"
      Hitos de pago y su variación contra la línea base:
        hitos query plan.hitos "SELECT i.id, i.name, c.finish, c.baseline_finish, c.finish_variance_days FROM items i
          JOIN computed c ON c.item_id = i.id WHERE i.type = 'milestone' AND i.class = 'payment'"
      Recursos sobreasignados:
        hitos query plan.hitos "SELECT name, peak_percent, overallocated_days FROM resources WHERE overallocated_days > 0
          ORDER BY peak_percent DESC""#,
r#"Abfragen (nur lesend, SQLite-SQL über den berechneten Plan):
  hitos query <plan.hitos> "SELECT …" [--json|--csv] [--before anderer.hitos] [--impact ID=P5D]
  hitos query <plan.hitos> --tables        (Schema: Tabellen, Spalten und was jede enthält)
    Eine einzige SELECT- oder WITH-Anweisung; sie ändert den Plan nie. "-" statt der Abfrage liest sie von der Standardeingabe.
    Planungsfunktionen werden wie Tabellen abgefragt: SELECT * FROM downstream WHERE item_id = 'T19'
    (critical_path, upstream, downstream, drivers; events mit --before; impact mit --impact).
    Beispiele:
      Kritische Vorgänge einer Phase mit ihren Kosten:
        hitos query plan.hitos "SELECT i.id, i.name, c.start, c.finish, c.cost FROM items i JOIN computed c ON c.item_id = i.id
          WHERE c.critical AND i.parent = 'T2' ORDER BY c.start"
      Zahlungsmeilensteine und ihre Abweichung vom Basisplan:
        hitos query plan.hitos "SELECT i.id, i.name, c.finish, c.baseline_finish, c.finish_variance_days FROM items i
          JOIN computed c ON c.item_id = i.id WHERE i.type = 'milestone' AND i.class = 'payment'"
      Überlastete Ressourcen:
        hitos query plan.hitos "SELECT name, peak_percent, overallocated_days FROM resources WHERE overallocated_days > 0
          ORDER BY peak_percent DESC""#),
];
