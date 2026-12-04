# Hitos-Benutzerhandbuch

*[English](user-guide.md) · [Español](guia-de-uso.md) · Deutsch*

Hitos begleitet ein Projekt von Anfang bis Ende: Plan anlegen, Vorgänge verknüpfen, Ressourcen und Kosten zuordnen, Basisplan speichern, Fortschritt aktualisieren und auf Verzögerungen reagieren. Jede Änderung wird in der `.hitos`-Datei gespeichert und kann rückgängig gemacht werden.

Voraussetzungen: das Programm `hitos` (wird mit `cargo build --release` erstellt und liegt dann in `target/release/hitos.exe`) und, für die Bearbeitung im Browser, `dist/hitos.wasm` (`bash scripts/build-wasm.sh`).

**Sprache.** Die Befehlszeilenoptionen haben englische Namen; die spanischen funktionieren weiterhin (`--name` oder `--nombre`, `--start` oder `--inicio`, `--duration` oder `--duracion`). Meldungen erscheinen in der Sprache, die mit `--lang en|es|de`, der Variablen `HITOS_LANG` oder ersatzweise über die Systemsprache gewählt wird. `hitos` ohne Argumente zeigt alle Befehle an.

**Ohne Befehle.** Doppelklicken Sie auf `hitos.exe` (oder geben Sie `hitos start` ein): Im Browser öffnet sich eine Seite mit **Neuer Plan** (Name, Anfang und Arbeitszeit), **Meine Pläne** und **Aus MS Project importieren** (eine aus MS Project gespeicherte XML-Datei). Die Pläne liegen in `Dokumente\Hitos`, jede Änderung wird automatisch gespeichert, und die Schaltfläche **Meine Pläne** im Plan führt zu dieser Seite zurück. Zum Beenden schließen Sie das schwarze Fenster. `hitos.wasm` muss neben `hitos.exe` liegen.

## 1. Projekt anlegen

```
hitos new kueche.hitos --name "Küchenumbau" --start 2027-03-01 --currency EUR
hitos new werk.hitos --name "Werk Süd" --start 2027-05-03 --from vorlagen/werk.hitos
```

- `--calendar` akzeptiert `lun-vie-8-17` (Montag bis Freitag, 8:00 bis 17:00 Uhr; Standard), `lun-vie-7-16`, `lun-sab-8-17` und `24x7`. Das sind die IDs der vordefinierten Kalender.
- `--from` kopiert eine Vorlage und verschiebt ihre Termine auf den neuen Projektanfang, ohne Fortschritt und ohne Basispläne.

## 2. Vorgänge, Meilensteine und Sammelvorgänge

```
hitos add kueche.hitos summary "Bauarbeiten"
hitos add kueche.hitos task "Abbruch" --duration 2d --under F1
hitos add kueche.hitos task "Sanitär" --duration 3d --under F1 --pred "T1"
hitos add kueche.hitos milestone "Küche fertig" --pred "T4" --class payment --deadline 2027-03-12
hitos set kueche.hitos T2 --duration 4d --name "Sanitär und Abflüsse"
hitos indent kueche.hitos T5        hitos outdent kueche.hitos T5
hitos move kueche.hitos T3 --after T1
hitos remove kueche.hitos T6        hitos remove kueche.hitos F2 --cascade
hitos show kueche.hitos --level 2 --costs
```

- IDs werden automatisch vergeben: `F1, F2…` für Sammelvorgänge (Phasen), `T1, T2…` für Vorgänge und `M1…` für Meilensteine. Mit `--id` wählen Sie selbst eine.
- Dauern werden wie in professionellen Planungsprogrammen geschrieben, mit englischen oder spanischen Einheiten: `3d` (Tage), `4h` (Stunden), `90m` (Minuten), `2w` (Wochen), `0,5d`. Deutsche Einheiten wie `3t` werden nicht erkannt.
- Wird ein Vorgang unter einem anderen eingerückt, wird der obere zum Sammelvorgang, wie in professionellen Planungsprogrammen.
- `--duration +2d` oder `-1d` addiert zur aktuellen Dauer bzw. zieht davon ab.
- Statt `task`, `milestone` und `summary` funktionieren auch die spanischen Wörter `tarea`, `hito` und `resumen`.

### Anfangs- und Endtermine eingeben (wie in professionellen Planungsprogrammen)

```
hitos set kueche.hitos T5 --start 10.03.2027          # beginnt nicht vor dem 10.03. (Einschränkung „Anfang nicht früher als“)
hitos set kueche.hitos T5 --start -                   # entfernt die Einschränkung: wieder „So früh wie möglich“
hitos set kueche.hitos T5 --finish 12.03.2027         # die Dauer reicht dann bis zum 12.03.
hitos set kueche.hitos T5 --constraint "MSO 10.03.2027 14:00"
```

- **Termine:** Tag vor Monat: `10.03.2027`, `10/03/2027`, `10.03.27`, `2027-03-10`, optional mit Uhrzeit (`10.03.2027 14:00`). Ohne Uhrzeit ist ein Anfang die erste Arbeitsminute dieses Tages und ein Ende die letzte.
- **Einen Anfang eingeben** setzt bei einem noch nicht begonnenen Vorgang die Einschränkung „Anfang nicht früher als“ (SNET) auf diesen Termin, genau wie in professionellen Planungsprogrammen; der Vorgang verschiebt sich und seine Nachfolger mit ihm. Hat der Vorgang schon begonnen, ändert sich sein aktueller Anfang. Hatte er eine andere Einschränkung (z. B. MSO), wird sie ersetzt, und Hitos weist darauf hin.
- **Projektbeginn:** Um den ganzen Plan zu verschieben (etwa weil sich die Vertragsunterzeichnung verzögert), ändern Sie das Feld „Projektbeginn“ in der Symbolleiste des Viewers oder `project.start` in der Datei. Alles ohne Vorgänger oder Einschränkung beginnt dort, der Rest verschiebt sich mit, ohne dass Vorgänge Einschränkungen bekommen.
- **Ein Ende eingeben** ändert bei einem nicht begonnenen Vorgang die Dauer, bei einem begonnenen die verbleibende Dauer (gezählt ab der Wiederaufnahme der Arbeit) und bei einem abgeschlossenen das aktuelle Ende.
- **Einschränkungen:** `SNET` „Anfang nicht früher als“, `SNLT` „Anfang nicht später als“, `FNET` „Ende nicht früher als“, `FNLT` „Ende nicht später als“, `MSO` „Muss anfangen am“, `MFO` „Muss enden am“, `ALAP` „So spät wie möglich“, `ASAP` „So früh wie möglich“. Geschrieben werden die englischen Kürzel; die deutschen Namen werden nicht erkannt, die spanischen aus MS Project schon (`no comenzar antes del 10/03/2027`). Vorgänger haben weiterhin Vorrang vor SNET: Kann ein Vorgang nicht am eingegebenen Termin beginnen, erklärt der Viewer, warum.

## 3. Vorgänge verknüpfen (mehrere Vorgänger)

Die Vorgängerspalte verwendet die Syntax von MS Project: Art der Anordnungsbeziehung (`FS`, `SS`, `FF`, `SF`) und Zeitabstand direkt hinter der ID, getrennt durch `;`. Die Kürzel sind die englischen: `FS` = Ende-Anfang (EA), `SS` = Anfang-Anfang (AA), `FF` = Ende-Ende (EE), `SF` = Anfang-Ende (AE).

```
hitos set kueche.hitos T4 --pred "T2; T3FF+1d; T1SS+50%"
hitos link kueche.hitos T1 T4 --type SS --lag 2d
hitos unlink kueche.hitos T1 T4
```

- Ohne Art ist die Beziehung `FS`. Eine Zahl ist eine **Zeilennummer** (`5` ist die fünfte Zeile in Gliederungsreihenfolge: jeder Sammelvorgang gefolgt von seinem Inhalt), dieselbe, die die Spalte „#“ im Viewer zeigt; IDs (`T5`) werden unverändert geschrieben. Die Beziehung wird immer über die ID gespeichert, Einfügen oder Verschieben von Zeilen ändert sie also nicht: Nur die angezeigten Nummern ändern sich. `hitos link` akzeptiert ebenfalls Zeilennummern.
- **Zeitabstand und negativer Zeitabstand:** `T1FS+2d` beginnt 2 Arbeitstage nach dem Ende von T1; `T3SS-1d` beginnt einen Tag *vor* dem Anfang von T3 (ein negativer Zeitabstand ist ein Vorlauf); `T4FF+50%` endet, wenn T4 endet, plus die Hälfte seiner Dauer. Der Zeitabstand wird in Tagen (`d`), Stunden (`h`), Wochen (`w`) oder in `%` des Vorgängers angegeben.
- **Jede Beziehung hat ihren eigenen Zeitabstand.** Bei mehreren Vorgängern (`T3FS+1d; T4FS+2d`) beginnt der Vorgang, sobald der anspruchsvollste es zulässt; ändert man den Zeitabstand eines Vorgängers, betrifft das nur diese Beziehung. `hitos link` auf eine bestehende Beziehung ändert deren Art oder Zeitabstand.
- Eine Beziehung mit einem **Sammelvorgang** gilt für alle seine Vorgänge: Beziehungen zu ihm lassen alle warten; Beziehungen von ihm lassen den Nachfolger auf den letzten warten.

## 4. Ressourcen, Zuordnungen und Kosten

```
hitos resource add kueche.hitos ana --name "Ana Lopez" --rate 35 --email ana@firma.de
hitos resource add kueche.hitos sanitaer --name "Sanitär Ruiz GmbH" --external --rate 45 --per-use 60
hitos resource add kueche.hitos fliesen --name "Fliesen" --type material --unit m2 --per-unit 28
hitos set kueche.hitos T2 --resources "sanitaer; ana[50%]"
hitos assign kueche.hitos T4 fliesen --quantity 18
hitos set kueche.hitos T4 --fixed-cost 250
hitos resource list kueche.hitos
```

| Art | Was es ist | Kosten |
| --- | --- | --- |
| `work` (Standard) | Personen oder Geräte, eigene oder `--external` | Stunden × Satz + Kosten pro Einsatz |
| `material` | Wird nach Menge verbraucht | Menge × Preis pro Einheit |
| `cost` | Ein Betrag pro Zuordnung (Reise, Lizenz) | Der Betrag (`--amount`) |

- **Arbeit** ist Dauer × Einheiten. Die Kosten eines Vorgangs sind die Summe seiner Zuordnungen und seiner festen Kosten; Sammelvorgänge und das Projekt summieren ihre Vorgänge.
- **Kosten = ausgegeben + verbleibend.** Das Ausgegebene ergibt sich aus dem Fortschritt (Schätzung × % abgeschlossen), aus den tatsächlich gearbeiteten Stunden jeder Person oder aus den erfassten Istkosten. Das Verbleibende ist die noch geplante Arbeit. Hat ein Vorgang schon mehr ausgegeben als geplant, zeigen das seine Kosten, seine Phase und das Projekt.
- **Satzänderungen nach Datum:** Steigt ein Satz mitten in einem Vorgang, zahlen die Stunden vor der Änderung den alten Satz, der Rest den neuen.
- **Ressourcenkalender:** Hat eine Ressource einen eigenen Kalender, arbeitet der Vorgang nur, wenn Vorgang und Ressource gleichzeitig Arbeitszeit haben, wie in professionellen Planungsprogrammen.
- **Überlastung:** Hitos warnt (HIT-Q040), wenn eine Ressource an einem Tag ihre Kapazität überschreitet, mit der Spitze in Prozent. Ein automatischer Kapazitätsabgleich findet nicht statt.

### Kosten: was ausgegeben ist, was bleibt und wann

> Die Kosten sind Schätzungen: Hitos berechnet sie aus den Sätzen, Beträgen und dem Fortschritt, die Sie eingeben. Die tatsächlichen Kosten können abweichen; gleichen Sie sie mit Ihren Rechnungen und Ihrer Buchhaltung ab.

- **Informationen zum Vorgang → Kosten** (Doppelklick auf die Zeilennummer): Fixkosten und **wann sie anfallen** (am Anfang, anteilig über die Arbeit, am Ende), die **Istkosten** (leer lassen, dann aus dem Fortschritt) und pro Person **Überstunden** und **Ist-Arbeit** in Stunden.
- **Ist-Arbeit pro Person:** Erfasst jemand die tatsächlich gearbeiteten Stunden, sind seine Kosten diese Stunden plus die noch geplante Arbeit. Die anderen folgen weiter dem Fortschritt.
- **Überstunden:** Stunden der Arbeit, die zum **Überstundensatz** der Person (Bereich Ressourcen) bezahlt werden. Sie ändern weder Termine noch die Gesamtarbeit.
- **Wann die Kosten anfallen** (Ressource oder Fixkosten): Das ändert nicht, wie viel etwas kostet, nur in welchen Monat es fällt. Ein Lieferant, der bei Lieferung bezahlt wird, ist „am Ende“; eine Anzahlung „am Anfang“.
- **Ansicht Kosten** (Schaltfläche neben **Gantt** und **Ressourcenauslastung**): was auf jeden Tag, jede Woche oder jeden Monat fällt, pro Person und Fixkosten, mit der **S-Kurve**: Prognose (ausgegeben + verbleibend), Basisplan (gestrichelt) und das bis zum Statusdatum Ausgegebene. Außerdem eigene Ressourcen, Dritte und Fixkosten getrennt. Im Terminal: `hitos costs plan.hitos --step month` (`--json`, `--csv`).
- Der **Statusbericht** enthält die S-Kurve und die Aufteilung nach Herkunft.
- **Mit einer früheren Version gespeicherte Pläne** öffnen sich unverändert. Hitos berechnet sie neu: Termine ändern sich nicht; Kosten nur dort, wo Istkosten über der Schätzung erfasst wurden (jetzt zeigen die Kosten das) oder wo sich ein Satz mitten in einem Vorgang ändert.

Eine Ressource, ihre Abwesenheiten und ihre Verfügbarkeit ändern:

```
hitos resource set kueche.hitos ana --capacity 50% --rate 38 --calendar spaetschicht
hitos resource absence kueche.hitos ana --from 2027-08-02 --to 2027-08-13 --name Urlaub
hitos resource absence kueche.hitos ana --from 2027-03-05 --hours 08:00-12:00 --name "Arzttermin"
hitos resource availability kueche.hitos ana --to 2027-03-14 --capacity 0
hitos resource availability kueche.hitos ana --from 2027-03-15 --to 2027-04-30 --capacity 50%
hitos resource availability kueche.hitos ana --clear
```

- **Abwesenheiten** (Urlaub, Krankheit, ein freier Tag) sind Ausnahmen im Kalender der Person und **verschieben die Termine** ihrer Vorgänge. Hat die Person keinen eigenen Kalender, legt Hitos `res-ana` an, abgeleitet von ihrem bisherigen oder vom Projektkalender, und ordnet ihn ihr zu. Mit `--hours` geben Sie die Stunden an, die an diesem Tag doch gearbeitet werden.
- **Kapazität** (`--capacity`): welcher Anteil der Arbeitszeit dem Plan zur Verfügung steht (100 % = Vollzeit). **Verfügbarkeit**: Kapazität nach Zeiträumen (`--from`/`--to`, jeweils optional); für einen Tag gilt der letzte Zeitraum, der ihn abdeckt, und, wenn keiner, die allgemeine Kapazität. Sie zählt nur für die Überlastung und verschiebt keine Termine.
- `hitos resource list` zeigt Kalender und Kapazität jeder Ressource (`+2p`: zwei Verfügbarkeitszeiträume).
- **Ressourcen abgleichen** (wie der Kapazitätsabgleich professioneller Planungsprogramme): `hitos level plan.hitos` oder die Schaltfläche **Ressourcen abgleichen** im Ressourcenbereich des Viewers. Verzögert nicht begonnene Vorgänge, sodass niemand überlastet ist: Von den sich überschneidenden wartet der später beginnende (bei Gleichstand der mit mehr Puffer), bis der andere endet. Die Verzögerung steht am Vorgang (`levelingDelay`, Spalte „Abgleichsverzögerung“), und „Warum dieser Termin“ erklärt sie. Sie wird wie in professionellen Planungsprogrammen in fortlaufenden Tagen gemessen („3 fTage“) und unverändert nach und aus MSPDI übernommen. Begonnene Vorgänge und solche mit MSO/MFO werden nicht verschoben; was sich nicht lösen lässt, wird gemeldet. **Abgleich löschen** (oder `hitos level plan.hitos --clear`) entfernt alle Verzögerungen. Lässt sich rückgängig machen.
- Die spanischen Unterbefehle `ausencia` und `disponible` funktionieren ebenfalls.

### Ressourcen auswählen und ihre Auslastung sehen (im Browser)

- **Ressourcenauswahl.** Doppelklick (oder Enter) in der Spalte Ressourcen oder die Schaltfläche **Ressourcen…** in der Leiste öffnet die Auswahl. Filtern nach Name, **Gruppe oder Abteilung** (Feld `group` der Ressource: „Elektro“, „Bau“…), intern oder extern, Art und **„Nur in diesem Zeitraum verfügbar“**. Neben jeder Person steht, wie belegt sie im Zeitraum des Vorgangs außerhalb davon ist (rot, wenn schon voll). Wer gebraucht wird, wird angehakt und sein % eingetragen („20“ = 20 % des Arbeitstags). Dort lässt sich auch eine neue Ressource anlegen. Direkt in die Zelle schreiben (`pedro[20%]; ana`) funktioniert weiterhin.
- **Mehrere Zeilen auf einmal.** Mit mehreren gewählten Zeilen (Strg oder Umschalt + Klick) ordnet die Auswahl allen zu. Wer nur einigen zugeordnet ist, erscheint halb angehakt und bleibt unverändert, solange man ihn nicht anfasst.
- **Eine Bauleitung auf einer Phase.** Sie wird der Phase (dem Sammelvorgang) zugeordnet, z. B. `marta[20%]`: Sie arbeitet diese 20 % über die gesamte Spanne der Phase, die ihr folgt, wenn sie sich verschiebt. Zusätzlich kann sie einzelnen Vorgängen zugeordnet werden; die Auslastungen addieren sich. Ihre Kosten zählen in der Phase, ihr Fortschritt ist der der Phase.
- **Ressourcenauslastung.** Die Schaltfläche **Ressourcenauslastung** neben **Gantt** zeigt jede Person nach Tagen, Wochen oder Monaten in % eines vollen Arbeitstags, rot, wo ein Tag ihre Kapazität überschreitet. ▸ klappt ihre Vorgänge auf; ein Klick auf eine Zelle zeigt, welche Vorgänge sie füllen, mit **Im Gantt zeigen** und **Ressourcen abgleichen**. Filter nach Gruppe, intern oder extern und „Nur überlastete“.
- **Gantt-Filter nach Ressource.** Die Auswahlliste **Ressource** im Gantt zeigt nur die Vorgänge und Phasen dieser Person.
- Die Gruppe wird im Ressourcenbereich gesetzt („Gruppe / Abteilung“) oder mit `hitos resource set plan.hitos pedro --group Elektro`.

## 5. Kalender und Feiertage

Ein Kalender legt fest, an welchen Tagen und zu welchen Zeiten gearbeitet wird. Der Projektkalender gilt für alle Vorgänge; ein Vorgang oder eine Ressource kann einen eigenen haben.

```
hitos calendar list kueche.hitos
hitos calendar show kueche.hitos lun-vie-8-17          # aufgelöste Woche, Stunden pro Tag und Woche, Ausnahmen
hitos calendar set kueche.hitos lun-vie-8-17 --days mon-fri --hours 08:00-12:00,13:00-17:00
hitos calendar set kueche.hitos lun-vie-8-17 --day fri --hours 08:00-14:00 --day sat --nonworking
hitos calendar set kueche.hitos lun-vie-8-17 --day fri --hours -      # Freitag gilt wieder die allgemeine Arbeitszeit
hitos calendar set kueche.hitos lun-vie-8-17 --hours-per-day 8
```

- **Arbeitszeit je Wochentag:** `--days` legt die Arbeitstage fest und `--hours` die allgemeine Arbeitszeit; `--day X --hours ..` gibt einem Tag eine eigene Arbeitszeit und `--day X --nonworking` macht ihn arbeitsfrei. Tage werden englisch oder spanisch abgekürzt (`mon-fri`, `mon,wed,fri`) oder als Zahl geschrieben (`1,2,3`, 1 = Montag). **Deutsche Abkürzungen funktionieren nicht:** `Di` wird abgelehnt und `Do` als Sonntag (spanisch *domingo*) gelesen.
- **Stunden pro Tag** (`--hours-per-day`, wie in professionellen Planungsprogrammen): wie viele Stunden „1d“ bei der Eingabe von Dauern sind. Standard ist der längste Arbeitstag der Woche.

**Basiskalender.** Ein Kalender kann von einem anderen abgeleitet sein: Er übernimmt dessen Woche und Feiertage und ergänzt seine eigenen (fallen beide auf denselben Tag, gilt seine eigene Angabe). So erreicht ein Feiertag im Projektkalender alle persönlichen Kalender, die darauf basieren.

```
hitos calendar new kueche.hitos spaetschicht --name "Spätschicht" --base lun-vie-8-17
hitos calendar set kueche.hitos spaetschicht --hours 14:00-22:00
hitos calendar new kueche.hitos werkstatt --preset lun-sab-8-17      # vordefiniert: lun-vie-8-17, lun-vie-7-16, lun-sab-8-17, 24x7
hitos calendar default kueche.hitos werkstatt                        # wird zum Projektkalender
hitos calendar remove kueche.hitos werkstatt                         # nur, wenn ihn nichts verwendet
```

**Feiertage und Ausnahmen:**

```
hitos calendar exception kueche.hitos lun-vie-8-17 --date 2027-05-01 --name "Tag der Arbeit"
hitos calendar exception kueche.hitos lun-vie-8-17 --date 2027-08-02 --to 2027-08-13 --name "Betriebsferien"
hitos calendar exception kueche.hitos lun-vie-8-17 --date 2027-12-24 --hours 08:00-12:00 --yearly --name Heiligabend
hitos calendar exception kueche.hitos lun-vie-8-17 --date 2027-04-10 --hours 08:00-13:00 --name "Nacharbeitssamstag"
hitos calendar import-ics kueche.hitos lun-vie-8-17 feiertage-2027.ics
hitos calendar remove-exception kueche.hitos lun-vie-8-17 --date 2027-05-01      # oder --name "Tag der Arbeit"
```

Ohne `--hours` ist der Tag (oder Zeitraum) arbeitsfrei; mit `--hours` wird nur zu diesen Zeiten gearbeitet, auch an einem sonst freien Tag. `--yearly` wiederholt die Ausnahme jedes Jahr. Wird ein Datum erneut angegeben, ersetzt es die frühere Ausnahme; wird dieselbe `.ics`-Datei zweimal importiert, entstehen keine doppelten Feiertage.

Persönliche Kalender und Abwesenheiten stehen in Abschnitt 4.

## 6. Basisplan

```
hitos baseline kueche.hitos --name "Angenommenes Angebot"          # BL0, wird zum aktiven Basisplan
hitos baseline kueche.hitos --id BL1 --name "Neuplanung April"
hitos baseline kueche.hitos --active BL1
hitos baseline kueche.hitos --id BL0 --only T7,T8                  # nimmt neue Vorgänge auf, ohne den Rest zu ändern
hitos baseline kueche.hitos --compare BL0 BL1
```

Bei aktivem Basisplan zeigen `show` und der Viewer die Terminabweichung (in Arbeitstagen) und die Kostenabweichung.

Im Viewer erledigt der Bereich **Basispläne** (unter Kalender) dasselbe ohne Terminal: einen neuen speichern oder einen bestehenden überschreiben (mit Rückfrage, rückgängig machbar), nur die ausgewählten Vorgänge speichern und wählen, womit der Plan verglichen wird. Damit der Vergleich mit dem Vertrag erhalten bleibt, speichern Sie jede Neuplanung als neuen Basisplan und lassen den ursprünglichen unverändert.

## 7. Fortschritt aktualisieren

```
hitos progress kueche.hitos --status-date 2027-03-08 --up-to-date   # alles bis zu diesem Datum Geplante gilt als erledigt
hitos progress kueche.hitos T2 --pct 40 --remaining 3d              # 40 % erledigt, es bleiben 3 Tage statt der geplanten
hitos progress kueche.hitos T3 --finish 2027-03-05                  # abgeschlossen
hitos progress kueche.hitos T5 --start 2027-03-09
```

- `--up-to-date` entspricht „Projekt aktualisieren“ in MS Project. Danach korrigieren Sie nur die Vorgänge, die nicht wie geplant verlaufen sind.
- **Verbleibende Arbeit** beginnt nie vor dem Statusdatum.

### „Wir sind spät dran: Wir brauchen 2 Tage mehr“

Der übliche Fall mitten in einem Vorgang: Er ist zu 50 % abgeschlossen, das Statusdatum ist heute, und es zeigt sich, dass mindestens zwei Tage mehr als geplant nötig sind.

```
hitos progress kueche.hitos T2 --pct 50                 # was erledigt ist
hitos progress kueche.hitos T2 --remaining +2d          # was bleibt: zwei Tage mehr als bisher übrig
hitos set kueche.hitos T2 --finish 15.03.2027           # oder direkt: er endet am 15.03.
```

- `--remaining` akzeptiert einen Wert (`3d`, was ab jetzt bleibt) oder eine Änderung (`+2d`, `-1d`). Das Ende verschiebt sich und die Nachfolger mit ihm; die Engine zählt die verbleibende Dauer ab der Wiederaufnahme der Arbeit (dem Ende des erledigten Teils oder, falls später, dem Statusdatum).
- Steigt der Prozentsatz später, wird die zusätzlich erledigte Arbeit von der verbleibenden abgezogen: Die gesamte Arbeit ändert sich nicht, wie in professionellen Planungsprogrammen.
- `--start -` löscht den aktuellen Anfang (der Vorgang gilt wieder als nicht begonnen) und `--finish -` das aktuelle Ende (er wird wieder geöffnet).

### Fertigstellungswert (Earned Value)

Mit einem **Statusdatum** und einem **Basisplan mit Kosten** berechnet Hitos den Fertigstellungswert nach der üblichen Methode (Earned Value):

- **PV (Planwert):** was laut Basisplan bis zum Statusdatum ausgegeben sein sollte.
- **EV (Fertigstellungswert):** Basisplankosten × % abgeschlossen.
- **AC (Istkosten):** was ausgegeben wurde.
- **SPI** = EV / PV (unter 1: Verzug) und **CPI** = EV / AC (unter 1: teurer als geplant).
- **EAC:** was es am Ende kosten wird, wenn die Kosteneffizienz gleich bleibt; **VAC:** die Abweichung vom Budget.

`hitos show` fasst es in einer Zeile zusammen; der Viewer zeigt die Karte **Fertigstellungswert** und unter Spalten „Planwert“, „Fertigstellungswert“, SPI, CPI und EAC je Vorgang und Phase.

### Ansicht Wochenplan: wer was diese Woche hat

Die Schaltfläche **Wochenplan** neben **Gantt** listet die Vorgänge dieser und der nächsten Wochen auf, wie eine Teamtafel. Jede Zeile zeigt, wer ihn ausführt und wer verantwortlich ist, einen farbigen Status, den Fortschritt, das Ende und eine Zeile mit dem Wichtigsten („Hätte am Mi 25.11. enden sollen“, „Wartet auf: Genehmigung“, den Grund der Blockierung).

- **Status**, von Hitos berechnet, niemand muss ihn pflegen: *Erledigt*, *In Arbeit*, *Nicht begonnen*, *Wartet* (ein Vorgang, von dem er abhängt, ist nicht fertig), *Verspätet* (hätte schon beginnen oder enden sollen, liegt beim % Abgeschlossen zurück, endet nach dem Basisplan oder dem Stichtag) und *Blockiert*.
- **Blockiert** ist das Einzige, was Sie selbst setzen, für ein Problem, das der Plan nicht sieht (eine fehlende Genehmigung, Warten auf den Kunden): in den Vorgangsinformationen **Blockiert** anhaken und den Grund schreiben. Termine verschieben sich dadurch nicht.
- **Führt aus** und **Verantwortlich** sind zwei verschiedene Fragen. *Führt aus* sind die dem Vorgang zugeordneten Ressourcen (Ressourcen im Gantt): Ihre Stunden und Kosten zählen. *Verantwortlich* ist, wer für ihn einsteht und ihn verfolgt; gewählt in den Vorgangsinformationen für einen Vorgang oder eine ganze Phase, deren Vorgänge ihn übernehmen („Ana (Phase)“). Die Leitung einer Phase muss keinem Vorgang zugeordnet sein und zählt daher keine Stunden. Auch das Gantt zeigt es: **Ansicht → Spalten → Verantwortlich**.
- „Diese Woche“ ist die Woche des Statusdatums, ohne Statusdatum die von heute. **Nach Woche**, **Nach Verantwortlichem** (was jede Leitung verfolgt, mit der ausführenden Person) oder **Nach Ressource** (die Arbeit jeder Person); wie viele Wochen, nur eine Person, Erledigte ausblenden.
- **E-Mail-Entwurf** (bei **Nach Verantwortlichem** oder **Nach Ressource**): lädt pro Person eine E-Mail mit all ihren Vorgängen herunter (für Verantwortliche mit der ausführenden Person je Vorgang), gruppiert nach verspätet, blockiert, in Arbeit, beginnen diese Woche, demnächst und abgeschlossen. Per Doppelklick öffnet sie sich in Outlook (oder Ihrem E-Mail-Programm) als Entwurf an die E-Mail-Adresse der Person, bereit zum Prüfen und Senden. Nichts wird automatisch gesendet, und jede Person bekommt eine E-Mail, nie eine pro Vorgang.
- Im Terminal: `hitos week plan.hitos [--person ana] [--weeks 3]`; `--eml Ordner` schreibt die Entwürfe aller Verantwortlichen (`--for resource`: aller Ressourcen).

## 8. Trigger: auf Ereignisse reagieren

```
hitos trigger recipes
hitos trigger add kueche.hitos --recipe hito-se-mueve --days 1 --class payment --notify mail --to kunde@beispiel.de
hitos trigger add kueche.hitos --recipe fin-se-atrasa --days 5 --agent planer
hitos trigger add kueche.hitos --recipe tarea-terminada --task M1 --api erp-rechnungen
hitos trigger activate kueche.hitos TR-1
hitos run kueche.hitos                 # ein Durchlauf: erkennt Änderungen, führt Aktives aus, hält Aktionen mit hohem Risiko zur Freigabe zurück
hitos runs kueche.hitos                hitos approve kueche.hitos <ausführung>
```

- **Rezepte** erzeugen einen Trigger, ohne CEL zu schreiben. `hitos trigger recipes` listet sie auf; ihre Namen sind spanisch: `hito-se-mueve` (ein Meilenstein verschiebt sich um mehr als N Tage), `fin-se-atrasa` (das Projektende verzögert sich um N Tage oder mehr), `tarea-terminada` (ein Vorgang oder Meilenstein wird abgeschlossen), `fecha-limite` (ein Stichtag gerät in Gefahr), `debia-empezar` (ein Vorgang hätte laut neuem Statusdatum beginnen sollen und hat nicht begonnen), `entra-en-ruta-critica` (ein Vorgang gerät auf den kritischen Pfad).
- **Jeder Trigger beginnt inaktiv.** Ein neuer oder geänderter Trigger wirkt erst, wenn jemand ihn prüft und aktiviert.
- **Aliasnamen** (`mail`, `planer`, `erp-rechnungen`) werden in `.hitos-runtime/<projekt>/connectors.json` konfiguriert, außerhalb des Plans.
- **Aktionen mit hohem Risiko** (Agent, lokales Programm) warten immer auf Freigabe.

## 9. Rückgängig, Verlauf und Simulation

```
hitos history kueche.hitos
hitos undo kueche.hitos        hitos redo kueche.hitos
hitos set kueche.hitos T4 --duration 6d --dry-run       # zeigt die Auswirkung, ohne zu speichern
hitos apply kueche.hitos aenderungen.json               # eine von Hand geschriebene Transaktion
```

- Der Verlauf liegt in `.hitos-history/` neben dem Plan. Er behält die letzten 200 Änderungen und 30 Tageskopien. Um das auf Ihrem Rechner zu ändern, schreiben Sie `{"history": {"entries": 500, "backups": 90}}` in `settings.json` in Ihrem Konfigurationsordner (`%APPDATA%\hitos`, `$XDG_CONFIG_HOME/hitos` oder `~/.config/hitos`) oder setzen Sie `HITOS_HISTORY_ENTRIES` und `HITOS_HISTORY_BACKUPS`, die Vorrang haben. `0` bedeutet unbegrenzt.
- Wurde die Datei außerhalb von Hitos geändert, verweigert `undo` die Ausführung, außer mit `--force`.

## 10. Im Browser arbeiten

```
hitos serve kueche.hitos --open
hitos serve kueche.hitos --open --triggers     # zusätzlich reagiert die Laufzeitumgebung auf jede Änderung
```

- **Speichern:** Der Viewer öffnet sich unter `http://127.0.0.1:7311`, und jede Bearbeitung wird in der Datei und im Verlauf gespeichert. Rückgängig und Wiederholen im Viewer nutzen denselben Verlauf.
- **Sicherheit:** Er lauscht nur auf Ihrem Rechner, und jede Sitzung verwendet ein zufälliges Token.
- **Ohne Server:** `hitos export-html kueche.hitos -o kueche.html --wasm dist/hitos.wasm` erzeugt eine eigenständige Datei, in der man ebenfalls bearbeiten und eine Kopie speichern kann.
- **Sprache:** Der Viewer hat eine Sprachauswahl (English, Español, Deutsch).

**Bearbeiten wie in einem professionellen Planungsprogramm.** Doppelklick, Eingabetaste oder F2 auf einer Zelle startet die Bearbeitung (oder einfach lostippen); Tab springt zur nächsten Zelle, die Eingabetaste bestätigt und springt in die nächste Zeile.

- **Zeilennummer („#“):** Die erste Spalte nummeriert die Zeilen in Gliederungsreihenfolge, wie die Spalte Nr. in MS Project. Diese Nummer geben Sie bei den Vorgängern ein. Beim Einfügen oder Verschieben von Zeilen ändern sich die Nummern, die Beziehungen aber nicht: Sie werden über die feste ID jedes Vorgangs (`T5`) gespeichert, die im rechten Bereich neben „Zeile n“ steht.
- **Vorgänge nacheinander eingeben:** Die letzte Zeile der Tabelle, „Neuen Vorgang eingeben…“, legt einen Vorgang an, sobald Sie seinen Namen eingeben. Die Eingabetaste legt ihn an und bereitet den nächsten vor; Tab legt ihn an und springt zu seiner Dauer (danach führt die Eingabetaste zurück zur neuen Zeile). In einem leeren Plan ist sie die erste Zeile. Neue Vorgänge dauern 1 d, beginnen so früh wie möglich und werden nicht automatisch verknüpft.
- **Überall einfügen:** Fährt die Maus über eine Zeile, erscheint links ein „+“, das einen Vorgang **darunter** auf derselben Ebene einfügt (in einem aufgeklappten Sammelvorgang als dessen ersten Vorgang). Die Taste **Einfg** fügt einen Vorgang **über** der gewählten Zeile ein, wie in professionellen Planungsprogrammen. Der neue Vorgang ist bereit für die Eingabe seines Namens.
- **Aus Excel einfügen:** Ist eine Namenszelle gewählt (oder tippen Sie in der neuen Zeile), erzeugt das Einfügen mehrerer Zeilen je einen Vorgang pro Zeile unterhalb dieser Zeile. Hat der eingefügte Text eine zweite Spalte, ist sie die Dauer (`Fassade⇥4d`).
- **Vorgänger per Klick wählen:** Während Sie die Vorgängerzelle bearbeiten (oder über das „+“, das darin erscheint), klicken Sie auf eine andere Zeile oder ihren Balken: Ihre Nummer wird hinzugefügt (FS). Ein Hinweis oben erinnert daran; die Eingabetaste übernimmt, Esc bricht ab. Im rechten Bereich macht „In der Tabelle wählen“ dasselbe, verknüpft aber bei jedem Klick, bis Sie Esc drücken. Die Vorgängertabelle im Bereich zeigt jeden Vorgänger als `#3 Name`, und ihre Zeile „Hinzufügen“ akzeptiert eine Zeilennummer.
- **Mehrere verknüpfen:** Wählen Sie Zeilen mit Strg+Klick (einzeln) oder Umschalt+Klick (einen Bereich) und klicken Sie auf **Verknüpfen** (Strg+F2): Sie werden in Zeilenreihenfolge Ende-Anfang verkettet. **Verknüpfung aufheben** (Strg+Umschalt+F2) entfernt die Beziehungen zwischen den gewählten Zeilen; bei einer einzigen Zeile alle ihre Beziehungen. Wählen Sie einen Sammelvorgang und seine Vorgänge, wird der Sammelvorgang übersprungen.
- **Durch Ziehen verknüpfen:** Fährt die Maus über einen Balken, erscheint kurz vor seinem Anfang und kurz hinter seinem Ende je ein kleiner Kreis, außerhalb des Balkens, damit auch ein kurzer Balken beide hat. Ziehen Sie einen davon auf eine andere Zeile: Wo Sie ablegen, bestimmt das andere Ende. Links von der Mitte des Balkens dieser Zeile verknüpft mit ihrem Anfang, rechts davon mit ihrem Ende; es zählt die ganze Zeile, nicht nur der Balken, so dass auch kurze Balken leicht zu treffen sind. Vom Endkreis ergibt die linke Hälfte Ende-Anfang (FS), die rechte FF; vom Anfangskreis SS oder SF. Beim Ziehen sehen Sie die Linie, einen Punkt am Ende, das verbunden wird, und die Art der Beziehung. Esc bricht ab. Das Ziehen des Balkens selbst verschiebt ihn weiterhin, und sein rechter Rand ändert weiterhin das Ende.
- **Aufteilung zwischen Tabelle und Gantt:** Die senkrechte Linie zwischen Tabelle und Diagramm lässt sich ziehen (oder nach dem Fokussieren mit den Pfeiltasten verschieben). Ist die Tabelle schmaler, bleiben „#“ und der Name fest, und die übrigen Spalten rollen mit der Leiste, die darunter erscheint (oder mit Umschalt + Mausrad); ist sie breiter als die Tabelle, wird die Namensspalte breiter. Der Browser merkt sich die Breite; ein Doppelklick setzt sie zurück.

| Taste | Wirkung |
| --- | --- |
| Eingabe, F2, Doppelklick | Zelle bearbeiten (Lostippen bearbeitet sie ebenfalls) |
| Eingabe (beim Bearbeiten) | Bestätigen und in die nächste Zeile; in der letzten öffnet sich die neue Zeile |
| Tab / Umschalt+Tab (beim Bearbeiten) | Bestätigen und zur nächsten / vorherigen Zelle |
| Esc | Bearbeitung, Auswahlmodus oder Ziehen abbrechen |
| Pfeiltasten | In der Tabelle bewegen; Umschalt+↑/↓ erweitert die Zeilenauswahl |
| Tab / Umschalt+Tab auf einem Namen | Tiefer stufen / höher stufen (auch Alt+Umschalt+→/←) |
| Einfg | Vorgang über der gewählten Zeile einfügen |
| Entf | Gewählte Zeile löschen |
| Strg+F2 / Strg+Umschalt+F2 | Gewählte Zeilen verknüpfen / Verknüpfung aufheben |
| Strg+Klick, Umschalt+Klick | Mehrere Zeilen wählen |
| Strg+Z / Strg+Y | Rückgängig / Wiederholen |

- **Spalten:** Anfang und Ende werden standardmäßig angezeigt und können überschrieben werden (Anfang → „Anfang nicht früher als“; Ende → Dauer, oder die verbleibende Dauer, wenn der Vorgang begonnen hat). Unter „Spalten“ lassen sich Verbleibend (akzeptiert `+2d`), Aktueller Anfang, Aktuelles Ende und Einschränkung (`SNET 10.03.2027`, `ALAP`; leer = so früh wie möglich) hinzufügen. Ein Vorgang mit Einschränkung zeigt neben dem Namen ein kleines Kalendersymbol; fahren Sie mit der Maus darüber, um zu sehen, welche.
- **Balken ziehen:** Das Verschieben eines Balkens legt seinen Anfang fest (SNET auf diesen Termin, in ganzen Tagen); das Ziehen seines rechten Randes ändert das Ende (die Dauer bzw. die verbleibende Dauer, wenn er begonnen hat). Auch Meilensteine lassen sich ziehen. Während des Ziehens sehen Sie den neuen Termin; Esc bricht ab. Ein abgeschlossener Vorgang lässt sich nicht ziehen, ein begonnener nur verlängern. Das funktioniert mit Maus und Finger; per Tastatur leisten die Zellen dasselbe.
- **Zeilen per Ziehen verschieben:** Greifen Sie die Zeilennummer (beim Überfahren erscheint links ein gepunkteter Griff) und ziehen Sie sie. **Zwischen zwei Zeilen** abgelegt, landet sie dort, auf der Ebene der Zeile darüber (oder als erste Zeile eines geöffneten Sammelvorgangs); eine Linie zeigt die Stelle. **Auf einer Zeile** abgelegt, landet sie darin, am Ende; war es ein Vorgang, wird er zum Sammelvorgang, wie beim Einrücken. Ein Sammelvorgang wird mit allem verschoben, was er enthält. Verknüpfungen ändern sich nicht, nur die Zeilennummern. Mit mehreren ausgewählten Zeilen (Strg oder Umschalt + Klick) ziehen Sie eine beliebige davon, und alle werden verschoben, zusammen und in ihrer Reihenfolge. Esc bricht ab. Nur in der Ansicht „Alle“ und mit der Maus.
- **Drucken oder als PDF speichern:** Die Schaltfläche **Drucken** (oder Strg+P) druckt den Plan so, wie Sie ihn sehen (eingeklappte Zeilen, Filter und Spalten), im Querformat, mit dem Gantt-Diagramm auf Seitenbreite, der Statusdatumslinie und dem Basisplan. Für ein PDF wählen Sie im Druckdialog des Browsers „Als PDF speichern“.
- **Vorgang aktualisieren** (rechter Bereich, wenn ein Vorgang gewählt ist): % abgeschlossen, aktueller Anfang, verbleibende Dauer und aktuelles Ende, wie im Dialog von MS Project. Die Schaltflächen „+1 d“ und „+2 d“ addieren Tage zur verbleibenden Dauer: der schnelle Weg zu sagen „wir sind spät dran“. Darunter die Einschränkung.
- **Spalte Nachfolger:** wie in professionellen Planungsprogrammen, mit derselben Syntax wie die Vorgänger (`5; 7SS+1d`). Wer sie schreibt, ersetzt alle Nachfolger dieser Zeile. Falls sie fehlt, über „Spalten“ hinzufügen.
- **Sammelvorgänge verknüpfen:** Auch Sammelvorgangszeilen nehmen Vorgänger und Nachfolger an (Zelle, Bereich oder Ziehen). Eine Beziehung zu einem Sammelvorgang lässt alle seine Vorgänge warten; jeder Vorgang behält zusätzlich seine eigenen, und das spätere Datum gilt (Spezifikation §7.5). Ein Sammelvorgang kann nicht mit einem Vorgang verknüpft werden, den er enthält.
- **Vorgänger und Nachfolger:** Der Bereich zeigt eine Tabelle je Seite, eine Zeile je Beziehung, mit Art und Zeitabstand (`2d`, `-1d` für einen negativen Zeitabstand, `4h`, `50%`) und einer Schaltfläche zum Entfernen; die letzte Zeile fügt eine hinzu. Von einem Vorgang aus lassen sich auch die Beziehungen zu seinen Nachfolgern bearbeiten. Die Vorgängerspalte (`1FS+2d; 3SS-1d`, nach Zeilennummer) bleibt der schnelle Weg; fährt die Maus über die Zelle, erscheinen die Namen. Fährt die Maus über einen Balken, erscheinen seine Vorgänger mit ihren Zeitabständen.
- **Jede Änderung** wird mit einer Beschriftung im Verlauf gespeichert, und Rückgängig macht sie rückgängig.

### Weitere Werkzeuge im Browser

- **Zeilen kopieren, ausschneiden und einfügen** (Strg+C/X/V), mit Gliederung, Beziehungen und Ressourcen, auch in einen anderen Plan. **Nach unten ausfüllen** (Strg+D) und **Strg+Enter**, um das Eingegebene auf alle gewählten Zeilen anzuwenden.
- **Suchen** (Strg+F) nach Name, ID, Zeilennummer oder Notizen. **Rechtsklick** (oder Umschalt+F10) auf eine Zeile: einfügen, kopieren, ausschneiden, einfügen, einrücken, verknüpfen, Ressourcen, Informationen, Notizen.
- **Sortieren** per Klick auf einen Spaltenkopf (innerhalb jeder Phase) und **filtern** mit dem Feld „Filtern…“, in einer Spalte oder in allen.
- **Notizen** im rechten Bereich, mit Symbol in der Zeile. Neue Spalten: PSP-Code, Gesamtpuffer, geplanter Anfang und geplantes Ende, Abweichungen und Stichtag (bearbeitbar).
- **Informationen zum Vorgang** (Umschalt+F2 oder Doppelklick auf „#“): Allgemein, Vorgänger, Ressourcen, Spezial (Kalender, Einschränkung) und Notizen, dazu die **Balkenfarbe**.
- Zeile **Anzeigen**: kritischer Weg ein/aus, Fortschrittslinie, Zeitachse, geteilte Ansicht (Gantt und Auslastung der Ressourcen der gewählten Zeile) und welcher Basisplan gezeichnet wird. **Periodischer Vorgang…** legt eine Phase mit einem Vorgang je Wiederholung an.
- **Exportieren**: MS Project (XML), die sichtbare Tabelle als CSV und die `.hitos`-Datei. **Statusbericht**: Kennzahlen, Meilensteine, verspätete Vorgänge, kritischer Weg, überlastete Ressourcen und Änderungen der Woche, zum Drucken oder als PDF.
- **Verlauf**: alle Änderungen mit wer und wann; mit einer Version vergleichen oder zu ihr zurückkehren (als weitere Änderung erfasst), sie benennen und die täglichen Kopien nutzen.
- **Regeln**: Trigger aus Rezepten aktivieren, pausieren und hinzufügen, Ausführungen genehmigen und Connectors (SMTP-E-Mail, Webhook) einrichten, ohne Passwörter zu speichern.
- **KI**: ein Modell eines beliebigen Anbieters verbinden, mit Schnellanfragen fragen und jeden Vorschlag mit seiner Wirkung auf das Ende annehmen oder ablehnen. Auch `hitos ask plan.hitos "Frage"`.
- **Hilfe** öffnet den Schnellstart; **F1** die Tastenkürzel.

## 11. Mehrere Projekte

Projekte lassen sich auf zwei Arten zusammenführen:

**Einfügen** (kopiert und verschmilzt zu einem einzigen Plan):
```
hitos insert werk.hitos elektroinstallation.hitos --under F3
```
Kollidierende IDs erhalten ein Präfix (`andere.T5`), Beziehungen werden neu zugeordnet, gleiche Kalender werden wiederverwendet, und eine Ressource mit derselben ID ist dieselbe Ressource.

**Programm** (Portfolio: Jedes Projekt bleibt in seiner Datei, und alle werden gemeinsam berechnet):
```
hitos program new werke.hitos --name "Werksprogramm 2027" --start 2027-03-01
hitos program add werke.hitos werk-nord.hitos --id nord
hitos program add werke.hitos werk-sued.hitos --id sued
hitos program link werke.hitos nord:M3 sued:E1 --type FS --lag 2d
hitos program schedule werke.hitos -o werke.kombiniert.hitos
hitos program export-html werke.hitos -o werke.html --wasm dist/hitos.wasm
```
- **Anfang jedes Projekts:** Jedes Teilprojekt behält seinen eigenen Anfang.
- **Gemeinsame Ressourcen:** Eine Ressource mit derselben ID in zwei Projekten ist dieselbe Person, und ihre Überlastung wird über beide hinweg berechnet.
- **Projekt nicht verfügbar:** Fehlt seine Datei, werden seine zuletzt bekannten Termine verwendet, und es wird als veraltet markiert.
- **Im Viewer** ist jedes Projekt eine Zeile der Ebene 1. Mit der Ebenenauswahl sehen Sie das Portfolio nach Phasen (Ebene 2) ohne Details.

### Portfolio: der Status aller Projekte auf einen Blick

Ein **Portfolio** zeigt mehrere Pläne nebeneinander, den schlechtesten zuerst, damit eine Führungskraft sofort sieht, was aus dem Ruder läuft. Es liest die Pläne nur: Von hier aus wird kein Plan geändert.

**Anlegen.** Auf der Startseite **Neues Portfolio** → Namen eingeben, Pläne ankreuzen und **Portfolio erstellen**. Es wird als `.hitos`-Datei neben Ihren Plänen gespeichert und erscheint unter **Meine Pläne** mit der Kennzeichnung „Portfolio“. Mit Befehlen: `hitos portfolio new bau.hitos --name "Bau 2027" nord.hitos sued.hitos`.

**Was Sie sehen**, eine Zeile pro Plan:
- Eine **Ampel** und den Grund in einer Zeile: rot (*kritisch*), gelb (*gefährdet*), grün (*im Plan*) oder grau (*Datei nicht verfügbar*).
- **Ende** und **Abweichung** gegenüber dem Basisplan, **Fortschritt**, **Kosten** gegenüber dem Basisplan, den **nächsten Meilenstein**, **verspätete Vorgänge**, gefährdete **Abhängigkeiten** zu anderen Plänen und wann der Plan zuletzt **aktualisiert** wurde (sein Statusdatum).
- Ein Klick auf eine Zeile zeigt alle Gründe und die verspäteten Vorgänge. **Plan öffnen** öffnet ihn im Editor; dessen Startseiten-Schaltfläche führt zurück zum Portfolio.
- Darunter: eine **Zeitleiste** mit einem Balken pro Plan, seinem Basisplan-Ende und dem nächsten Meilenstein, und die Liste der **gefährdeten Abhängigkeiten**.

**Die Ampel:**
- **Rot:** Ende 10 oder mehr Arbeitstage nach dem Basisplan, Kosten 10 % oder mehr darüber, ein Stichtag, der verfehlt wird, oder ein Plan, der sich nicht berechnen lässt.
- **Gelb:** jede Abweichung oder Mehrkosten, verspätete Vorgänge, eine gefährdete Abhängigkeit zu einem anderen Plan, kein Basisplan oder ein **nicht aktualisierter** Plan: Sein Statusdatum ist älter als 14 Tage, oder er hat keines, obwohl er begonnen hat. Ein Plan, der pünktlich aussieht, den aber niemand aktualisiert, ist der gefährliche Fall.
- **Grün:** nichts davon.
- Die Schwellenwerte lassen sich in der Portfolio-Datei ändern: `"project": {"portfolio": {"redSlipDays": 10, "redCostPercent": 10, "staleDays": 14}}`.

**Immer aktuell.** Das Portfolio speichert, wo jeder Plan liegt, keine Kopie. Bei jedem Öffnen und alle paar Sekunden, solange es geöffnet ist, liest es die Pläne so, wie ihre Eigentümer sie zuletzt gespeichert haben. Legen Sie Pläne und Portfolio in einen **freigegebenen Ordner** (ein Netzlaufwerk oder eine auf dem Rechner synchronisierte SharePoint-, OneDrive- oder Teams-Bibliothek): Die Pfade werden relativ zum Portfolio gespeichert und funktionieren daher auf jedem Rechner, auch mit anderem Laufwerksbuchstaben. Lässt sich ein Plan nicht lesen, werden seine letzten bekannten Termine grau angezeigt.

**Was das Portfolio außerdem zeigt:**
- **Trend:** für jeden Plan, ob er schlechter oder besser als letzte Woche ist (▲ schlechter, ▼ besser, = unverändert): seine frühere Farbe, falls sie sich geändert hat, um wie viele Arbeitstage sich sein Ende verschoben hat und wie sich seine Kosten geändert haben. Das Portfolio speichert eine Momentaufnahme pro Woche in seiner eigenen Datei, daher erscheint der Trend ab der zweiten Woche. Oben steht, wie viele Pläne sich verschlechtert haben.
- **Alle Pläne:** das Budget (die Kosten laut Basisplan), die erwarteten Kosten und die Differenz, wenn alle Pläne dieselbe Währung verwenden.
- **Meilensteine der nächsten 30 Tage** aller Pläne, nach Datum, mit ihrer Abweichung gegenüber dem Basisplan, ob sie ihren Stichtag verfehlen, und wer verantwortlich ist (der *Verantwortliche* des Meilensteins oder seiner Phase). Die 30 Tage ändern Sie mit `"milestoneDays"`.
- **Überlastete Personen über Projekte hinweg:** Wer in mehreren Plänen arbeitet, kann in jedem einzelnen gut eingeplant sein und trotzdem mehr Arbeit haben, als er schaffen kann, wenn man die Pläne zusammennimmt. Das Portfolio addiert die tägliche Last jeder Person ab heute und listet, wer seine Kapazität überschreitet, wann und in welchen Plänen. Dieselbe Person wird an der E-Mail erkannt, sonst am Namen; geben Sie Personen daher in jedem Plan dieselbe E-Mail. Die Ampeln ändert das nicht.
- **Kombiniertes Gantt** (zweiter Reiter): alle Pläne auf einer Zeitachse, der schlechteste zuerst, mit ihren Phasen oder allen Vorgängen (**Anzeigen**: Pläne, Phasen, alle Vorgänge; ein Klick auf einen Plan öffnet oder schließt ihn). Die Balken zeigen Fortschritt, kritische Vorgänge und den Basisplan. Nur lesen: Termine ändern Sie im Plan selbst.
- **Notiz der Leitung** zu jedem Plan: Zeile anklicken, die vereinbarte Maßnahme oder den nächsten Schritt eintragen und **Notiz speichern**. Sie wird mit Datum in der Portfolio-Datei gespeichert, nie im Plan, und erscheint unter dem Namen des Plans.

**Versenden.** **Bericht (HTML)** speichert das Portfolio als eine Datei, die sich in jedem Browser ohne Hitos öffnet. **E-Mail-Entwurf** speichert eine `.eml` mit der Zusammenfassung als Text und dem Bericht im Anhang: Sie öffnet sich in Outlook oder einem anderen Mailprogramm, um Empfänger hinzuzufügen und zu senden; nichts wird automatisch gesendet. **Drucken / PDF** druckt die Seite oder speichert sie als PDF.

Im Terminal: `hitos portfolio bau.hitos` gibt dieselbe Übersicht aus (`--json` für andere Programme, `--html bericht.html` für den Bericht, `--eml entwurf.eml` für den E-Mail-Entwurf).

### Andere Projekte in Ihrem sehen (Verweise)

Ihr Plan hängt von Projekten ab, die Sie nicht verantworten: dem eines Lieferanten, der Konstruktion, einer anderen Baustelle. Mit einem **Verweis** sehen Sie diese in Ihrem Plan, aktuell und schreibgeschützt, und verknüpfen Ihre Vorgänge mit dem, was sie liefern. Deren Datei wird nie verändert.

**1. Das andere Projekt veröffentlicht seine Schnittstellen-Meilensteine.** Nur Veröffentlichtes kann von außen verknüpft werden; der Rest bleibt intern:
```
hitos publish montage.hitos M1                      (liefert: andere dürfen davon abhängen)
hitos publish montage.hitos M2 --key fat             (mit gewähltem Schlüssel)
hitos publish montage.hitos T9 --needs               (benötigt etwas von außen)
```
Der Schlüssel (`schaltschrank-vor-ort`, `fat`) bleibt gleich, auch wenn sich Nummer oder Name des Vorgangs ändern: Der Eigentümer kann seinen Plan umbauen, ohne jemandem etwas kaputtzumachen.

**2. Sie fügen es als Verweis hinzu und verknüpfen sich.** Im Viewer (`hitos serve`): Schaltfläche **Andere Projekte** oben rechts → Plan aus der Liste wählen (sie sucht `.hitos`-Dateien in Ihrem Ordner und den benachbarten) oder Pfad eingeben → **Projekt hinzufügen**. Um einen eigenen Vorgang zu veröffentlichen, wählen Sie ihn aus: In seinem Bereich steht **Für andere Pläne veröffentlichen**. Mit Befehlen:
```
hitos ref add baustelle.hitos ../lieferant/montage.hitos        (Kurzname: elektromontage)
hitos link baustelle.hitos elektromontage#schaltschrank-vor-ort T2
```
- Im Viewer erscheinen seine Elemente nach Ihren, grau und mit Schloss. Sie können auch deren Zeilennummer in die Spalte Vorgänger schreiben oder von deren Balken ziehen.
- Beim Verknüpfen wird Ihr Vorgang automatisch veröffentlicht (als „benötigt“ oder „liefert“), damit die Gegenseite sieht, dass Sie von ihr abhängen.
- `hitos publish baustelle.hitos --suggest` veröffentlicht auf einmal alle Ihre mit anderen Plänen verknüpften Vorgänge.

**Alles sehen und mit jedem Vorgang verknüpfen.** Standardmäßig sehen Sie den anderen Plan vollständig, eingeklappt in einer Zeile (mit ▸ aufklappen). Seine veröffentlichten Meilensteine tragen ihren Schlüssel (`#schaltschrank-vor-ort`): Sie sind Zusagen und die beste Wahl. Sie können sich auch mit jedem anderen Vorgang verknüpfen (`elektromontage:T5`), mit einer Warnung (`HIT-M027`): Das ist interne Planung und kann sich ändern, ohne dass man dort weiß, dass Sie davon abhängen. Verknüpfungen zwischen zwei Vorgängen des anderen Plans werden nie angelegt.

**Ist Ihr Vorgang Vorgänger eines Vorgangs der Gegenseite**, verschiebt sich dieser nicht: Die Gegenseite erhält eine **Anfrage**. Beim Öffnen ihres Plans sieht sie „Baustelle Nord bittet, dass Ihre Verdrahtung nach seinem Schaltschrankbau beginnt“, mit **Anzeigen**, **Ablehnen** und **Annehmen**. Nimmt sie an, fügt ihr Plan selbst den Verweis auf Ihren und die Verknüpfung hinzu, und ihr Vorgang folgt fortan Ihrem. Lehnt sie ab, ändert sich nichts, und es wird nicht erneut gefragt. In Ihrem Plan zeigt die Verknüpfung „wartet“, „angenommen“ oder „abgelehnt“. Entfernen Sie eine angenommene Verknüpfung, erhält die Gegenseite einen Hinweis und entscheidet, ob sie ihre entfernt. Mit Befehlen: `hitos requests montage.hitos` und `hitos requests montage.hitos accept 1`. Die Anfrage liegt neben ihrem Plan in `montage.hitos.requests`; ihre `.hitos`-Datei wird nie verändert.

**3. Was passiert, wenn sich Termine ändern:**
- **Deren Lieferung verzögert sich:** Ihr Vorgang verschiebt sich. Mit offenem `hitos serve` sehen Sie es nach wenigen Sekunden („Verweise aktualisiert“); ohne mit `hitos ref refresh baustelle.hitos`. `hitos ref list baustelle.hitos` zeigt, ob sich seit dem letzten Lesen etwas geändert hat.
- **Ihre Lieferung kommt zu spät für das, was die Gegenseite braucht:** deren Vorgang verschiebt sich nicht. Sie sehen die Warnung `HIT-M023` („T1 kommt 2 Arbeitstage zu spät für „schaltschrank“ von „konstruktion““) und den negativen Puffer.
- **Ein verknüpfter Meilenstein wird nicht mehr veröffentlicht:** Die Verknüpfung wird nicht gelöscht; sie ist unterbrochen (`HIT-M024`) und behält ihren letzten Termin.
- **Deren Datei fehlt** (anderer Ordner, anderer Computer): Die letzte in Ihrem Plan gespeicherte Kopie wird verwendet und als veraltet markiert.
- Andere Pläne zählen weder für Ihr Ende noch für Ihren kritischen Pfad.

**Was die Gegenseite von Ihrem Plan sieht:** alles außer Kosten, Ressourcen, E-Mail-Adressen und Notizen. Um nur Ihre veröffentlichten Meilensteine zu zeigen (etwa einem Kunden), setzen Sie `"share": "published"` in `project`. Kosten, Ressourcen, E-Mail-Adressen und Notizen werden nie kopiert.

### Eigentümer und laufende Bearbeitung

```
hitos user "Ana Pérez"            (Ihr Name auf diesem Computer, einmalig)
hitos owner montage.hitos         (ab jetzt gehört der Plan Ihnen)
```
- Wer nicht Eigentümer ist, öffnet ihn **schreibgeschützt**, mit Hinweis und zwei Schaltflächen: **Eigene Kopie anlegen** (ein anderes Projekt, dessen Eigentümer man ist) oder **Trotzdem bearbeiten** (wird im Verlauf festgehalten).
- Solange jemand ihn mit `hitos serve` bearbeitet, liegt neben der Datei eine `montage.hitos.lock`. Wer ihn gleichzeitig öffnet, sieht ihn schreibgeschützt und erhält die Änderungen, sobald gespeichert wird. Wurde das Programm unsauber beendet, verfällt die Sperre nach 10 Minuten.
- Das sind Absprachen zwischen Menschen, keine Berechtigungen: Wer die Datei schreiben kann, kann sie ändern. Echte Berechtigungen kommen mit dem Server.

## 12. SQL-Abfragen

```
hitos query kueche.hitos --tables
hitos query kueche.hitos "SELECT i.name, c.finish, c.total_slack_days FROM items i JOIN computed c ON c.item_id = i.id WHERE c.critical ORDER BY c.start"
hitos query kueche.hitos "SELECT * FROM downstream d JOIN items i ON i.id = d.descendant_id WHERE d.item_id = 'T2'" --csv
hitos query kueche.hitos "SELECT * FROM events" --before kueche-vorwoche.hitos
hitos query kueche.hitos "SELECT * FROM impact ORDER BY finish_delta_days DESC" --impact T2=P5D
```
- **Nur lesend:** Es sind nur Leseabfragen erlaubt; die Datei wird nie verändert.
- **Tabellen:** `project`, `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`, `events` (mit `--before`) und `impact` (mit `--impact`). `total_slack_days` ist der Gesamtpuffer in Arbeitstagen.
- **Ausgabe:** `--json` und `--csv` ändern das Format.

## 13. Agenten (beliebige KI, Agenten-Framework oder eigener Agent)

Ein Agent **liest den Plan und schlägt Änderungen vor**; er schreibt nie hinein. Die Engine berechnet jeden Vorschlag neu, und Sie entscheiden.

### Eine KI verbinden (optional)

Hitos funktioniert vollständig ohne KI: Die Schaltfläche **Prüfung**, das Gantt-Diagramm, Ressourcen, Kosten, Berichte und Importe brauchen nie eine. Die Schaltfläche **KI** öffnet den Assistenten; ist noch nichts verbunden, zeigt er ein kurzes Formular:

1. **Art:** *Ollama (auf diesem Computer)*, *OpenAI oder kompatibel* (auch Mistral, Groq, OpenRouter, DeepSeek, LM Studio…) oder *Anthropic*.
2. **Adresse:** leer lassen, um die des Anbieters zu verwenden; nur für einen anderen kompatiblen Dienst oder einen entfernten Server ausfüllen.
3. **Modell:** Bei Ollama bietet die Liste die auf diesem Rechner installierten Modelle an; bei den anderen der Modellname des Anbieters.
4. **API-Schlüssel** (nicht bei Ollama): der Schlüssel Ihres Kontos beim Anbieter.
5. **Verbinden.** Hitos prüft zuerst, ob der Dienst antwortet, der Schlüssel akzeptiert wird und das Modell existiert, und sagt sonst klar, was fehlt (zum Beispiel „Ollama antwortet nicht“ oder „Installieren Sie es mit: ollama pull qwen3:8b“).

- **Einmal pro Rechner:** Die Verbindung gilt für alle Ihre Pläne. Sie liegt in Ihrem Einstellungsordner (`%APPDATA%\hitos\connectors.json` unter Windows, sonst `~/.config/hitos/`), nie in einem Plan; wer einen Plan teilt, teilt sie also nicht.
- **Der Schlüssel wird nie in eine Datei geschrieben:** Er kommt in den Anmeldeinformationsspeicher des Systems (Windows-Anmeldeinformationsverwaltung, macOS-Schlüsselbund oder Secret Service unter Linux, Eintrag `Hitos/<Name>`). Wer lieber eine Umgebungsvariable nutzt, gibt ihren Namen unter *Erweitert* an.
- **Ollama** ist kostenlos, und der Plan verlässt Ihren Rechner nicht: von ollama.com installieren, dann zum Beispiel `ollama pull qwen3:8b` im Terminal.
- **Verbindung testen** und **Trennen** stehen neben jeder verbundenen KI. Trennen löscht auch den gespeicherten Schlüssel.

```
hitos mcp kueche.hitos                                  # MCP-Server über stdio für Claude Code, Claude Desktop oder Hermes
hitos mcp kueche.hitos --http 127.0.0.1:7400            # über HTTP, mit Token
hitos trigger add kueche.hitos --recipe fin-se-atrasa --days 3 --agent planer
hitos proposals list kueche.hitos
hitos proposals show kueche.hitos 1                     # Änderungen, Begründungen und die von der Engine berechnete tatsächliche Auswirkung
hitos proposals accept kueche.hitos 1                   # wird wie jede andere Änderung angewendet: rückgängig machbar
hitos proposals reject kueche.hitos 1 --reason "Es gibt keinen zweiten Trupp"
```

Agenten lassen sich auch von Hand konfigurieren: für alle Pläne im Einstellungsordner (`connectors.json`, siehe oben) oder nur für einen Plan in `.hitos-runtime/<projekt>/connectors.json`, das bei gleichem Namen Vorrang hat. Ein Schlüssel wird mit `tokenEnv` (eine Umgebungsvariable) oder `credential` (ein Eintrag im Anmeldeinformationsspeicher des Systems) benannt:

```json
{
  "lokal":     {"type": "llm", "api": "ollama", "model": "qwen3:8b", "timeoutSeconds": 900},
  "openai":    {"type": "llm", "url": "https://api.openai.com/v1", "model": "gpt-5-mini", "tokenEnv": "OPENAI_API_KEY"},
  "anthropic": {"type": "llm", "api": "anthropic", "model": "claude-sonnet-5-5", "tokenEnv": "ANTHROPIC_API_KEY"},
  "planer":    {"type": "claude", "command": "claude", "mcp": true, "timeoutSeconds": 600},
  "hermes":    {"type": "hermes", "command": "hermes", "timeoutSeconds": 600},
  "openclaw":  {"type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN"},
  "mein-agent": {"type": "agent-cli", "command": "python", "args": ["C:/agenten/planer.py"]},
  "remote":    {"type": "agent-http", "url": "https://agenten.firma.de/planen", "tokenEnv": "AGENT_TOKEN"},
  "erp":       {"type": "command", "program": "C:/erp/melden.exe", "args": ["--event", "{0}", "{1}"]}
}
```

- **Welche Art wählen:** `llm` ruft ein Modell direkt auf, ohne Agenten-Framework: Das funktioniert mit jeder OpenAI-kompatiblen API (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) und mit der Anthropic-API. `claude`, `hermes` und `openclaw` starten diese Agenten-Frameworks, die den Plan zusätzlich über MCP abfragen können. `agent-cli` und `agent-http` sind für einen eigenen Agenten.
- **Ollama:** Verwenden Sie `"api": "ollama"` (standardmäßig unter `http://127.0.0.1:11434`). Dann fordert Hitos bei Ollama den Kontext an, den die Aufgabe braucht (ohne Angabe nutzt Ollama einen kurzen und schneidet die Anweisungen ab), und erzwingt die Form des Vertrags, sodass selbst ein 8B-Modell richtig antwortet. Mit `qwen3:8b` dauert eine Prüfung etwa 30 s. Nutzen andere Programme dasselbe Ollama, wartet die Anfrage, bis sie dran ist: Setzen Sie ein großzügiges `timeoutSeconds`. `options` wird mit dem zusammengeführt, was Hitos sendet (z. B. `{"options": {"temperature": 0}, "think": false}`).
- **Einen kompatiblen Agenten bauen:** Siehe `agentes/CONTRATO.md`; die Anweisungen, die man ihm mitgeben sollte, stehen in `agentes/INSTRUCCIONES.md`.
- **Berechtigungen:** Agenten und lokale Programme haben hohes Risiko und warten immer auf Freigabe (`hitos approve`).

### KI-Prüfer

Ein **Prüfer** sieht sich den ganzen Plan an: Er geht von der deterministischen Prüfung der Engine aus (`hitos review`, §17), erklärt und gewichtet sie, ergänzt, was nur jemand sieht, der das Projekt versteht (unsinnige Abhängigkeiten, typische fehlende Vorgänge, vage oder doppelte Namen, seltsame Schätzungen), und schlägt vor, wie sich gefährdete Meilensteine retten lassen. Jeder Agent eignet sich, auch ein lokales Modell über `llm`: Die Aufgabe enthält die Prüfung der Engine bereits in `context.review`.

```
hitos trigger add kueche.hitos --recipe review-plan --agent lokal
hitos trigger add kueche.hitos --recipe weekly-summary --agent lokal --notify mail
hitos trigger activate kueche.hitos TR-5                 # einzeln, die vier Trigger, die das Rezept anlegt
hitos run kueche.hitos                                   # nachdem sich Ende, ein Stichtag oder das Statusdatum geändert hat
hitos approve kueche.hitos <ausführung>
hitos run kueche.hitos
hitos proposals report kueche.hitos                      # der letzte Bericht; „proposals show“ zeigt ihn auch
```

- **Wann er läuft:** Das Rezept legt vier Trigger an: Das Projektende ändert sich, das Statusdatum ändert sich (die wöchentliche Aktualisierung, auch wenn sich nichts verschiebt), ein Stichtag gerät in Gefahr, oder ein neues Statusdatum überholt den geplanten Anfang eines Vorgangs. Passiert mehreres im selben `hitos run`, gibt es nur eine Prüfung.
- **Was er liefert:** gewöhnliche Vorschläge, die die Engine neu berechnet und die du annimmst oder ablehnst, und einen **Bericht**: Zusammenfassung, Befunde (`HIT-…` von der Engine, `AI-…` vom Prüfer) und mit `weekly-summary` die Wochenzusammenfassung: Schlagzeile, was sich verschoben hat, was zu entscheiden ist und was sich jede Person ansehen muss.
- **Versand:** Mit `--notify`, `--api` oder `--publish` wird der Bericht verschickt, sobald er da ist. Mit einem `outbox`-Konnektor landet er in `.hitos-runtime/<projekt>/outbox/`.
- **Er erfindet nie Termine:** Der Prüfer zitiert nur, was die Engine berechnet hat, und die Engine berechnet die Auswirkung jedes Vorschlags neu.
- Anweisungen für den Prüfer: `agentes/PRUEFER.md`.

## 14. Import und Export

```
hitos convert kundenplan.mpp -o plan.hitos                # MS Project (.mpp/.mpt) über MPXJ: pip install mpxj (benötigt Java)
hitos convert kundenplan.xml -o plan.hitos                # MSPDI (MS-Project-XML)
hitos convert baustelle.xlsx -o baustelle.hitos --start 2027-04-05 [--sheet Plan] [--calendar lun-vie-8-17]
hitos convert baustelle.csv -o baustelle.hitos --start 2027-04-05
hitos convert plan.hitos -o plan.xml                      # Export nach MS Project
hitos compare plan.hitos                                  # mit den von MS Project berechneten Terminen vergleichen
hitos progress-import plan.hitos fortschritt-kw12.xlsx    # Spalten: ID, %, verbleibend, aktueller Anfang, aktuelles Ende
```

**Excel und CSV.** Spalten werden an ihrer Überschrift erkannt, auf Englisch oder Spanisch (deutsche Überschriften werden noch nicht erkannt):

| Spalte | Wirkung |
| --- | --- |
| WBS / Outline level (PSP / Gliederungsebene) | Baut die Hierarchie auf. Ohne sie ergibt sich die Hierarchie aus der Einrückung des Namens |
| Name | Vorgangsname |
| Duration (Dauer) | Dauer; 0 ergibt einen Meilenstein |
| Predecessors (Vorgänger) | In der Syntax von MS Project; eine Zahl ist eine Zeile |
| Resources (Ressourcen) | `Ana[50%]; Montage GmbH` |
| Start, Fixed cost, % complete (Anfang, feste Kosten, % abgeschlossen) | Werden unverändert übernommen |

Jeder Import endet mit einem Bericht darüber, was übernommen, was angenähert und was verloren wurde.

## 15. Projektübergreifende Ressourcen (Thomas = Tom)

```
hitos pool new firma.hitos-pool
hitos convert baustelle.csv -o baustelle.hitos --pool firma.hitos-pool --interactive
hitos resources match baustelle.hitos --pool firma.hitos-pool                        # zeigt nur Vorschläge
hitos resources match baustelle.hitos --pool firma.hitos-pool --propose-map map.json
hitos resources match baustelle.hitos --pool firma.hitos-pool --map map.json         # wendet Ihre Entscheidungen an
```

- **Wie Übereinstimmungen gesucht werden:** Verglichen werden E-Mail, Name ohne Akzente und Groß-/Kleinschreibung, gelernte Aliasnamen, Kurzformen (die eingebaute Liste ist spanisch: Tomi, Pepe, Paco, Chema…) und Ähnlichkeit. Rechtsformen (GmbH, SL, S.A.) zählen nicht.
- **Was Sie entscheiden können:** für jede Ressource, ob sie eine bestehende ist, eine neue oder ignoriert wird.
- **Gelerntes bleibt erhalten:** Ihre Entscheidungen werden als Aliasnamen im Ressourcenpool gespeichert, und der nächste Import schlägt sie mit größerer Sicherheit vor.
- **Zwei Ressourcen werden nie ohne Rückfrage zusammengeführt,** außer wenn die E-Mail übereinstimmt, denn eine Verwechslung zweier Personen würde ihre Auslastung verfälschen.

## 16. Einen Plan weitergeben

**Was in einer `.hitos`-Datei steckt:** der gesamte Plan, also Vorgänge, Termine, Beziehungen, Kalender, Ressourcen (mit E-Mail, Firma und Sätzen), Zuordnungen, Kosten, Notizen, Fortschritt, Basispläne, Trigger, Erweiterungen (etwa die Daten aus MS Project) und `computed`, die gespeicherte Berechnung, die auch die Kosten je Vorgang und je Ressource enthält. **Was nie mitgeht:** Zugangsdaten und Adressen von Konnektoren (`.hitos-runtime/`), der Zustand der Laufzeitumgebung und der Verlauf (`.hitos-history/`).

Um den Plan ohne interne Daten an einen Kunden oder Subunternehmer zu schicken, erstellen Sie eine Kopie:

```
hitos share kueche.hitos -o kueche-kunde.hitos                            # entfernt standardmäßig Sensibles
hitos share kueche.hitos -o kueche-kunde.hitos --without avance,recursos  # zusätzlich Fortschritt und Ressourcennamen
hitos share kueche.hitos -o kueche-kunde.hitos --keep notas               # Standard, aber mit Notizen
hitos share kueche.hitos -o kueche-kunde.hitos --all                      # alle Kategorien
hitos share kueche.hitos -o kueche-kunde.html --html --wasm dist/hitos.wasm   # Viewer, der sich ohne das Programm öffnet
```

| Kategorie | Was entfernt wird | Standard |
| --- | --- | --- |
| `costos` (Kosten) | Sätze, feste und aktuelle Kosten, Beträge von Zuordnungen, Kosten im Basisplan, Währung und alle Kosten in `computed` | Ja |
| `emails` | E-Mail-Adressen | Ja |
| `empresa` (Firma) | Firma und Gruppe der Ressourcen | Ja |
| `notas` (Notizen) | Notizen, Beschreibungen und die Begründungen von Beziehungen | Ja |
| `triggers` | Trigger | Ja |
| `extensiones` (Erweiterungen) | Erweiterungen, einschließlich der Kennungen aus MS Project | Ja |
| `lineas-base` (Basispläne) | Basispläne und der aktive Basisplan | Nein |
| `avance` (Fortschritt) | Aktueller Anfang und aktuelles Ende, % abgeschlossen, verbleibende Dauer und Statusdatum | Nein |
| `recursos` (Ressourcen) | Namen und IDs der Ressourcen: Sie werden zu „Recurso 1“ und „R1“; die Zuordnungen bleiben erhalten | Nein |

- **Das Original bleibt unverändert,** und die Kopie darf nicht denselben Namen wie das Original haben.
- **Die Kopie wird neu berechnet:** `computed` ist neu und ohne Kosten, und die Kopie öffnet sich wie jeder andere Plan.
- **Ohne Fortschritt können sich Termine ändern:** Die Kopie zeigt den Plan, als hätte nichts begonnen, und der Bericht nennt, wie viele Elemente sich verschieben.
- **Der Bericht** nennt, was entfernt wurde, was erhalten bleibt (etwa die Zahl der Basispläne) und was sichtbar bleibt: Vorgänge, Meilensteine, Termine und, sofern `recursos` nicht entfernt wird, die Ressourcennamen. Er warnt auch, wenn noch Text übrig ist, der wie eine E-Mail-Adresse aussieht, etwa in einem Vorgangsnamen.
- **Im Browser:** Die Schaltfläche **Teilen…** bietet dieselben Kategorien an und lädt `<plan>-compartir.hitos` herunter. In der eigenständigen HTML-Datei lässt sich zusätzlich eine HTML-Kopie herunterladen.

## 17. Den Plan prüfen

`hitos review` prüft den Plan so, wie es eine erfahrene Terminplanerin täte: exakt und ohne KI. Der Befehl endet mit 0, auch wenn er etwas findet; mit 1 nur, wenn sich der Plan nicht berechnen lässt.

```
hitos review kueche.hitos                              # Befunde nach Kategorie gruppiert
hitos review kueche.hitos --only überwachung --min warnung
hitos review kueche.hitos --json                       # für andere Programme und Agenten
```

Jeder Befund enthält einen Code, den Schweregrad (Fehler, Warnung, Hinweis), den Vorgang, eine Meldung, einen Vorschlag und in `data` (mit `--json`) die Zahlen: Tage, Puffer, erwartete und gemeldete %.

| Kategorie | Was geprüft wird | Codes |
| --- | --- | --- |
| Struktur | Vorgänge ohne Vorgänger (außer dem ersten) oder ohne Nachfolger (außer dem, der das Projekt abschließt); Dauern über 20 Tage; feste Einschränkungen (Muss anfangen/enden am, Anfang/Ende nicht später als); Zeitabstände über 10 Tage und negative Zeitabstände; Zahlungsmeilensteine ohne Stichtag; doppelte Namen unter demselben Sammelvorgang; Anordnungsbeziehungen an Sammelvorgängen | `HIT-Q021`, `Q020`, `V001`–`V007` |
| Terminplan | Negativer Puffer (Fehler); beinahe kritische Vorgänge (unter 2 Tagen Puffer); überschrittene Stichtage oder solche mit weniger als 2 Tagen Spielraum; Projektende nach dem Basisplan | `HIT-C010`, `V010`–`V013` |
| Ressourcen | Vorgänge ohne Ressource (wenn der Plan Ressourcen hat); überlastete Ressourcen; Zuordnungen an Tagen, an denen die Ressource nicht verfügbar ist | `HIT-V020`, `Q040`, `V021` |
| Überwachung | Mit Statusdatum: hätte anfangen oder enden sollen; % abgeschlossen im Verzug oder voraus (um mehr als 25 Punkte). Mit Basisplan: laufende Vorgänge, deren Ende sich verschiebt, und Meilensteine, die sich um mehr als 5 Tage verschieben | `HIT-V030`–`V035` |

- **„Geplant“** heißt der Basisplan; ohne ihn der ohne Statusdatum berechnete Plan (wo jeder Vorgang stünde, wenn sich nichts verzögert hätte).
- **Viele gleiche Befunde** (mehr als 10 desselben Codes) werden zu einem mit der Liste der Vorgänge zusammengefasst, damit ein großer Plan nicht Hunderte Zeilen erzeugt.
- **Eigene Grenzwerte:** in der Datei `"project": {"review": {"maxDurationDays": 30, "nearCriticalDays": 3, "ignore": ["HIT-V007"]}}`. Schlüssel: `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`.
- **Im Browser:** Die Schaltfläche **Prüfung** in der oberen Leiste zeigt, wie viele Fehler und Warnungen es gibt; ein Klick öffnet den Bereich mit den Befunden nach Kategorie und einem Filter nach Schweregrad. Ein Klick auf einen Vorgang wählt ihn aus und zeigt ihn im Gantt-Diagramm. Die Prüfung läuft nach jeder Änderung von selbst erneut.
- **Für die KI:** Der KI-Prüfer (§13) geht von dieser Prüfung aus, die er in `context.review` erhält.
