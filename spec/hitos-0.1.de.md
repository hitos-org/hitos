# Hitos 0.1 – Spezifikation des Dateiformats und der Engine

*[English](hitos-0.1.md) · [Español](hitos-0.1.es.md) · Deutsch*

| | |
| --- | --- |
| **Version** | 0.1 (Entwurf) |
| **Datum** | 2026-11-04 |
| **Status** | Arbeitsentwurf. Vor 1.0 sind inkompatible Änderungen noch möglich (siehe §3.3). |
| **Normativer Text** | Englisch: [`hitos-0.1.md`](hitos-0.1.md). Dies ist eine Übersetzung, die mit denselben Abschnitten synchron gehalten wird; bei Abweichungen gilt der englische Text. Eine spanische Übersetzung liegt in [`hitos-0.1.es.md`](hitos-0.1.es.md). |
| **Schema** | [`schema/hitos-0.1.schema.json`](../schema/hitos-0.1.schema.json) (JSON Schema 2020-12) |
| **Testsuite** | [`conformance/`](../conformance/) |
| **Autor** | Henry Rasenack. Copyright © 2026. |
| **Lizenz** | Der Text dieser Spezifikation steht unter der Lizenz [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.de). |

## Zusammenfassung

Hitos ist ein offenes Dateiformat (`.hitos`) für Projektpläne, die auf Meilensteinen, ausdrucksstarken Anordnungsbeziehungen und Triggern aufbauen, zusammen mit den Regeln, nach denen eine Engine sie berechnet. Eine `.hitos`-Datei ist ein einzelnes JSON-Dokument, das die Entscheidungen eines Plans speichert (Vorgänge, Beziehungen, Kalender, Ressourcen, Basispläne, Regeln); Termine, Puffer, kritischer Pfad, Kosten und Ereignisse werden daraus deterministisch abgeleitet, sodass jede konforme Engine (Web, Befehlszeile, Desktop oder Server) genau dasselbe Ergebnis berechnet. Das Format ist darauf ausgelegt, von Menschen, Programmen und KI-Agenten gelesen und geschrieben zu werden.

## Inhalt

1. [Einleitung](#1-einleitung)
2. [Architektur (informativ)](#2-architektur-informativ)
3. [Dokumentformat](#3-dokumentformat)
4. [Feldreferenz](#4-feldreferenz)
5. [Zugehörige Dateien](#5-zugehörige-dateien)
6. [Validierung und Diagnosen](#6-validierung-und-diagnosen)
7. [Terminplanung](#7-terminplanung)
8. [Transaktionen](#8-transaktionen)
9. [Ereignisse](#9-ereignisse)
10. [Trigger und Konnektoren](#10-trigger-und-konnektoren)
11. [Agentenvertrag](#11-agentenvertrag)
12. [Abfragen](#12-abfragen)
13. [Konvertierung](#13-konvertierung)
14. [Konformität](#14-konformität)
15. [Sicherheitsaspekte](#15-sicherheitsaspekte)
16. [Datenschutzaspekte](#16-datenschutzaspekte)
17. [Medientyp und Dateierweiterungen](#17-medientyp-und-dateierweiterungen)
18. [Referenzen](#18-referenzen)
- [Anhang A. Ausführliches Beispiel (informativ)](#anhang-a-ausführliches-beispiel-informativ)
- [Anhang B. Befehlszeile (informativ)](#anhang-b-befehlszeile-informativ)
- [Anhang C. Lokale Laufzeitumgebung (informativ)](#anhang-c-lokale-laufzeitumgebung-informativ)
- [Anhang D. Implementierungsstand (informativ)](#anhang-d-implementierungsstand-informativ)
- [Anhang E. Offene Fragen (informativ)](#anhang-e-offene-fragen-informativ)

---

## 1. Einleitung

### 1.1 Geltungsbereich

Version 0.1 umfasst: ein Projekt pro Datei; Terminplanung nach der Methode des kritischen Pfads (CPM); Kalender mit Vererbung und Ausnahmen; Einschränkungen und Stichtage; Ressourcen, Zuordnungen und Kosten; Basispläne; Fortschrittsverfolgung; aus Planänderungen abgeleitete Ereignisse; Trigger; einen Agentenvertrag; Programme aus mehreren Projekten und gemeinsame Ressourcenpools; sowie die Konvertierung von und nach Microsoft Project (MSPDI).

Nicht Gegenstand von 0.1, aber mit im Modell reserviertem Platz: Monte-Carlo-Simulation, gleichzeitige Bearbeitung in Echtzeit und ein datenbankgestützter Mehrbenutzerspeicher.

### 1.2 Notationskonventionen

Die Schlüsselwörter **MUST**, **MUST NOT**, **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD**, **SHOULD NOT**, **RECOMMENDED**, **MAY** und **OPTIONAL** sind gemäß BCP 14 ([RFC 2119], [RFC 8174]) auszulegen, wenn, und nur wenn, sie in Großbuchstaben erscheinen. In dieser Übersetzung werden sie als **MUSS**, **DARF NICHT**, **SOLLTE**, **SOLLTE NICHT** und **KANN** (sowie **ERFORDERLICH**, **EMPFOHLEN** und **OPTIONAL**) geschrieben, mit derselben Bedeutung wie im englischen Text.

Als *(informativ)* gekennzeichnete Abschnitte und Anhänge enthalten keine Anforderungen. Alles andere ist normativ. Beispiele sind informativ, sofern nicht anders angegeben.

In Formeln ist `p` der Vorgänger einer Beziehung, `s` ihr Nachfolger und `lag` ihr Zeitabstand; `ES`, `EF`, `LS` und `LF` stehen für frühesten Anfang, frühestes Ende, spätesten Anfang und spätestes Ende.

### 1.3 Gestaltungsprinzipien (normativ)

Eine konforme Implementierung MUSS die folgenden Prinzipien einhalten; spätere Abschnitte präzisieren sie.

1. **Determinismus.** Dieselben Eingaben, Optionen und dieselbe Engine-Version MÜSSEN Byte für Byte denselben `computed`-Block erzeugen.
2. **Trennung.** Die Eingaben sind die maßgebliche Quelle. Der `computed`-Block ist ein verwerfbarer Cache; sein Löschen DARF NICHT zu Informationsverlust führen.
3. **Öffnen führt nichts aus.** Das Lesen, Validieren, Terminieren oder Anzeigen einer Datei DARF NICHT Aktionen, Netzwerkzugriffe oder Codeausführung auslösen.
4. **Keine Geheimnisse.** Eine Datei speichert Verbindungsaliase, niemals Zugangsdaten.
5. **Kein stiller Verlust.** Eine Engine MUSS Felder, die sie nicht versteht, erhalten, und jede Konvertierung MUSS melden, was sie nicht übernehmen konnte.
6. **Nachvollziehbarkeit.** Jeder berechnete Termin MUSS sich auf die Beziehung, die Einschränkung, den Kalender, das aktuelle Datum oder das Statusdatum zurückführen lassen, die ihn bestimmt haben (seinen *Treiber*).
7. **Kern ohne Seiteneffekte.** Die Berechnung DARF NICHT die Uhr, das Netzwerk oder den Datenträger lesen. Das Statusdatum und jede andere externe Tatsache gehen als Daten ein.

### 1.4 Terminologie

- **Element:** ein Vorgang, Meilenstein oder Sammelvorgang in `items`.
- **Blatt:** ein Vorgang oder Meilenstein (ein Element, das kein Sammelvorgang ist).
- **Arbeitsminute:** eine Minute innerhalb eines Arbeitszeitraums des maßgeblichen Kalenders.
- **Engine:** eine Implementierung der Berechnungsregeln dieses Dokuments.
- **Laufzeitumgebung (runtime):** die Komponente, die Trigger ausführt und Aktivierungen, Zugangsdaten und das Ausführungsprotokoll verwaltet. Sie ist nicht Teil der Datei.

## 2. Architektur (informativ)

Hitos ist ein einziger Kern, einmal geschrieben und für jede Plattform kompiliert, der sieben Engines koordiniert. Benutzeroberflächen implementieren niemals Terminplanungsregeln; sie fragen den Kern.

```mermaid
flowchart TB
  UI["Oberflächen: CLI · Web-Viewer (WASM) · Desktop · Server · MCP"] --> CORE["Kern (hitos-core)"]
  CORE --> V["Validierung"]
  CORE --> S["Terminplanung"]
  CORE --> Q["Abfragen"]
  CORE --> T["Trigger"]
  CORE --> C["Konvertierung"]
  CORE --> P["Persistenz"]
  CORE --> W["Ansichten"]
  T -. "Konnektoren (Laufzeitumgebung)" .-> EXT["Außenwelt: Webhooks, Agenten, Programme"]
  C -. "Dateien" .-> FMT["MSPDI, MPP über MPXJ, Excel, CSV, iCalendar"]
  P -. "Datenträger / Datenbank" .-> STORE[".hitos-Dateien, Verlauf"]
```

- **Validierung, Terminplanung und Abfragen** sind rein: keine Uhr, kein Netzwerk, kein Datenträger.
- **Trigger, Konvertierung und Persistenz** sind die einzigen Engines, die mit der Außenwelt in Berührung kommen, und zwar nur über die Laufzeitumgebung oder das Host-Programm, niemals, während eine Datei lediglich geöffnet wird.
- **Ansichten** wandeln Daten in eine Darstellungsstruktur um und überlassen das Zeichnen der Oberfläche.

## 3. Dokumentformat

### 3.1 Kodierung

Ein `.hitos`-Dokument MUSS ein einzelner JSON-Text ([RFC 8259]) in UTF-8-Kodierung sein, dessen Wert auf oberster Ebene ein Objekt ist. Implementierungen SOLLTEN es ohne Byte Order Mark schreiben.

### 3.2 Struktur der obersten Ebene

| Member | Erforderlich | Art | Inhalt |
| --- | --- | --- | --- |
| `hitos` | ja | Eingabe | Formatversion (§3.3) |
| `project` | ja | Eingabe | Identität, Anfang, Kalender, Statusdatum, aktiver Basisplan, Währung (§4.2) |
| `calendars` | nein | Eingabe | Definitionen der Arbeitszeit (§4.3) |
| `items` | ja | Eingabe | Vorgänge, Meilensteine und Sammelvorgänge (§4.4) |
| `links` | nein | Eingabe | Anordnungsbeziehungen (§4.5) |
| `resources` | nein | Eingabe | Personen, Geräte, Material- und Kostenressourcen (§4.6) |
| `assignments` | nein | Eingabe | Vorgängen zugeordnete Ressourcen (§4.7) |
| `baselines` | nein | Eingabe | Eingefrorene Termine und Kosten (§4.8) |
| `triggers` | nein | Eingabe | Ereignisgesteuerte Regeln (§4.9) |
| `views` | nein | Eingabe | Gespeicherte Ansichten (§4.10) |
| `extensions` | nein | Eingabe | Daten Dritter mit Namensraum (§4.11) |
| `subprojects` | nein | Eingabe | Nur in einem Programmdokument (§5.1) |
| `computed` | nein | Cache | Ergebnisse der letzten Berechnung (§4.12) |

### 3.3 Versionierung und unbekannte Felder

- Das Member `hitos` MUSS eine Zeichenkette `"MAJOR.MINOR"` sein. Dieses Dokument definiert `"0.1"`.
- Das Format folgt der semantischen Versionierung: Eine neue Minor-Version fügt nur optionale Member und Regeln hinzu, die das Ergebnis von Dokumenten, die unter der vorherigen Minor-Version gültig sind, nicht verändern; eine neue Major-Version kann die Kompatibilität brechen. Solange MAJOR `0` ist, KANN eine Minor-Version inkompatible Änderungen enthalten, die in ihrer Spezifikation aufgeführt sein MÜSSEN.
- Eine Engine, die die Major-Version eines Dokuments nicht unterstützt, SOLLTE es NICHT berechnen und KANN es schreibgeschützt öffnen (`HIT-E002`). Ein Dokument mit einer neueren Minor-Version, als die Engine unterstützt, wird mit der Warnung `HIT-Q001` berechnet: Es kann Member oder Regeln verwenden, die die Engine nicht kennt.
- `computed.engine` nennt die Engine, die den Cache geschrieben hat. Ein Cache, den eine andere Engine oder Version geschrieben hat, MUSS als veraltet gelten und vor der Verwendung zum Bearbeiten neu berechnet werden; eine Oberfläche SOLLTE warnen, wenn diese Engine neuer ist als die eigene, weil Personen, die den Plan teilen, andere Werte sehen können.
- Implementierungen MÜSSEN Member, die sie nicht verstehen (auf jeder Ebene, auch innerhalb von Elementen, Ressourcen und Triggern), beim Lesen und Schreiben eines Dokuments erhalten und DÜRFEN die Reihenfolge von Array-Elementen, deren Reihenfolge bedeutsam ist (`items`, `links`, `calendars[].exceptions`, `resources[].availability`), NICHT ändern. Die Reihenfolge der Member innerhalb von Objekten SOLLTE erhalten bleiben.
- Neue, von Dritten definierte Member SOLLTEN in `extensions` (§4.11) statt auf der obersten Ebene stehen.

### 3.4 Zeit, Mengen und Identität

- **Zeitpunkte** sind lokale Projektzeit in der Schreibweise `YYYY-MM-DD` oder `YYYY-MM-DDTHH:MM`, ohne Sekunden oder Zeitversatz. `project.timezone` ist, falls vorhanden, der Name einer IANA-Zeitzone, der Konsumenten mitteilt, wie der Plan auf einer globalen Zeitachse einzuordnen ist; die Berechnung rechnet keine Zeitzonen um.
- **Zeitpunkte nur mit Datum** bedeuten in anfangsartigen Feldern (`project.start`, `actualStart`, Datumsangaben von `SNET`/`SNLT`/`MSO`, `baselines[].items[].start`, `from` von Verfügbarkeit und Satz) den Beginn dieses Tages (00:00) und in endeartigen Feldern (`deadline`, `actualFinish`, Datumsangaben von `FNET`/`FNLT`/`MFO`, `baselines[].items[].finish`) das Ende dieses Tages (24:00).
- **Dauern** sind Arbeitszeitdauern im Stil von ISO 8601, beschränkt auf die Grammatik `-?P(nD)?(T(nH)?(nM)?)?` mit ganzzahligem `n` (zum Beispiel `P5D`, `PT4H`, `P1DT2H30M`). Die Bezeichner `W`, `Y`, Monat und Sekunde sowie Bruchteile sind nicht zulässig. `P1D` entspricht dem `hoursPerDay` des maßgeblichen Kalenders (§4.3). Ein negatives Vorzeichen ist nur bei Zeitabständen sinnvoll.
- **Interne Arithmetik** MUSS ganzzahlige Arbeitsminuten verwenden. Geldbeträge MÜSSEN als ganzzahlige Cent behandelt werden (Beträge werden auf den nächsten Cent gerundet, Hälften von null weg) und Ressourceneinheiten als ganzzahlige Tausendstel (`1` = `100%` = 1000). Engines DÜRFEN für Datumsarithmetik KEINE Gleitkommazahlen verwenden.
- **Einheiten** werden entweder als Zahl (`1` = eine Vollzeiteinheit, `0.5` = eine halbe) oder als Prozent-Zeichenkette (`"50%"`) geschrieben.
- **IDs** sind nicht leere Zeichenketten, eindeutig innerhalb ihrer Sammlung, dauerhaft und werden nie wiederverwendet. Eine Zeilennummer ist kein Bezeichner. Eine ID DARF durch eine Bearbeitung NICHT geändert werden (§8).

### 3.5 Eingabe-Hash und berechneter Cache

- `computed.inputHash` ist `"sha256:"`, gefolgt vom SHA-256-Wert in hexadezimaler Kleinschreibung über die kanonische Serialisierung des gesamten Dokuments **ohne** sein Member `computed`.
- Die kanonische Serialisierung folgt dem JSON Canonicalization Scheme ([RFC 8785]): kein bedeutungsloser Leerraum, Objekt-Member nach den UTF-16-Codeeinheiten ihrer Namen sortiert und Zahlen in ihrer kürzesten Form, sodass `40.0` und `40` denselben Hash ergeben.
- Ein Konsument MUSS einen `computed`-Block, dessen `inputHash` nicht zum Dokument passt, ignorieren (als nicht vorhanden behandeln) und SOLLTE ihn neu berechnen oder als veraltet darstellen.
- `computed` DARF NICHT als Eingabe für irgendeine Berechnung verwendet werden.

## 4. Feldreferenz

Sofern nicht anders angegeben, ist jedes hier aufgeführte Element optional. Standardwerte stehen in Klammern.

### 4.1 `hitos`

String; die Formatversion, `"0.1"`.

### 4.2 `project`

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | Projektkennung; wird im `source` von Ereignissen verwendet (§9). SOLLTE global eindeutig sein (zum Beispiel eine UUID). |
| `name` | string | Anzeigename. |
| `start` | instant | **Erforderlich.** Kein Vorgang beginnt vor der ersten Arbeitsminute zu oder nach diesem Zeitpunkt. |
| `calendar` | string | ID des Projektkalenders (`"standard"`). |
| `statusDate` | instant | Das Bezugsdatum („Stand“) für den Fortschritt (§7.7) und zeitbezogene Ereignisse (§9). |
| `timezone` | string | Name einer IANA-Zone; für Konsumenten informativ (§3.4). |
| `currency` | string | ISO-4217-Code für alle Beträge in der Datei. |
| `baseline` | string | ID des aktiven Basisplans (§4.8). Unbekannte ID: `HIT-R005`. |
| `review` | object | Grenzwerte der Planprüfung (§6.2): `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`. |

### 4.3 `calendars`

Ein Kalender legt fest, wann gearbeitet wird. Das Projekt, jedes Element und jede Ressource KANN einen anderen verwenden. Der Kalender `standard` ist immer definiert: Montag bis Freitag, `08:00-12:00` und `13:00-17:00`; ein Dokument KANN ihn neu definieren.

```json
{
  "id": "ana", "name": "Ana",
  "base": "office",
  "workdays": [1, 2, 3, 4, 5],
  "shifts": ["08:00-12:00", "13:00-17:00"],
  "week": {"5": ["08:00-14:00"], "6": []},
  "hoursPerDay": 8,
  "exceptions": [
    {"name": "Public holiday", "date": "2027-03-19"},
    {"name": "Christmas Eve", "every": "year", "date": "12-24", "shifts": ["08:00-12:00"]},
    {"name": "Vacation", "from": "2027-08-02", "to": "2027-08-13"}
  ]
}
```

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich.** Fehlt sie: `HIT-E011`. |
| `name` | string | Anzeigename. |
| `workdays` | int[] | Arbeitstage der Woche, `1` = Montag … `7` = Sonntag (`[1,2,3,4,5]`). |
| `shifts` | string[] | Arbeitszeiträume `"HH:MM-HH:MM"` jedes Arbeitstags, aufsteigend und ohne Überschneidung, Ende ≤ `24:00` (`["08:00-12:00","13:00-17:00"]`). Ungültig: `HIT-E012`. |
| `week` | object | Abweichung je Wochentag, Schlüssel `"1"`…`"7"`; `[]` macht diesen Tag arbeitsfrei. Wird nach `workdays`/`shifts` angewendet. |
| `hoursPerDay` | number | Länge von `P1D` in Stunden, `0 < h ≤ 24`. Standard: der längste Tag der aufgelösten Woche. |
| `exceptions` | object[] | Ein Tag (`date`: `YYYY-MM-DD`), ein Zeitraum (`from`, `to`, höchstens ca. 10 Jahre) oder jährlich (`every: "year"`, `date: "MM-DD"`). Ohne `shifts` ist der Tag arbeitsfrei; mit `shifts` hat er diese Stunden, wodurch auch ein normalerweise freier Tag (ein Samstag) zum Arbeitstag werden kann. Eine datierte Ausnahme hat am selben Tag Vorrang vor einer jährlichen. |
| `holidays` | instant[] | Kurzform für arbeitsfreie eintägige Ausnahmen. |
| `base` | string | Woche, `workdays`, `shifts`, `hoursPerDay` und Ausnahmen von einem anderen Kalender erben (§7.3). Unbekannter oder zirkulärer Basiskalender: `HIT-E014`. |

Ein Kalender, dessen aufgelöste Woche und Ausnahmen keine Arbeitszeit enthalten, ist ungültig (`HIT-E013`).

### 4.4 `items`

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich**, eindeutig (`HIT-E006`, `HIT-R002`). |
| `type` | `"task"`, `"milestone"`, `"summary"` | **Erforderlich** (`HIT-E007`). |
| `name` | string | Anzeigename. |
| `parent` | string | ID eines Sammelvorgangs (`HIT-R003`, wenn nicht vorhanden; `HIT-G002`, wenn kein Sammelvorgang oder zirkulär). Die Reihenfolge in `items` ist die Gliederungsreihenfolge. |
| `duration` | duration | **Für Vorgänge erforderlich** (`HIT-E008`); bei Meilensteinen und Sammelvorgängen ignoriert. `P0D` ist zulässig. |
| `calendar` | string | Kalender des Elements (Projektkalender). Unbekannt: `HIT-R001`. |
| `constraint` | object | `{"type": ASAP\|ALAP\|SNET\|SNLT\|FNET\|FNLT\|MSO\|MFO, "date": instant}`; `date` ist außer bei ASAP/ALAP erforderlich (`HIT-E017`). |
| `deadline` | instant | Angestrebtes Ende; verschiebt das Element nie (§7.6). |
| `actualStart`, `actualFinish` | instant | Aktuelle Termine; `actualFinish` setzt `actualStart` voraus (`HIT-E010`). |
| `percentComplete` | int 0–100 | % abgeschlossen bezogen auf die Dauer (`HIT-E010`, wenn außerhalb des Bereichs). |
| `remainingDuration` | duration | Neu geschätzte verbleibende Arbeit (`HIT-E019`). |
| `levelingDelay` | duration | Abgleichsverzögerung, in fortlaufender Zeit: `D` sind 24 Stunden (§7.13, `HIT-E022`). Wird vom Kapazitätsabgleich geschrieben. |
| `fixedCost` | number | Feste Kosten in der Projektwährung. |
| `fixedCostAccrual` | `start`, `prorated`, `end` | Wann die festen Kosten zeitlich anfallen (`prorated`) (§7.9.1, `HIT-E030`). |
| `actualCost` | number | Angegebene Ist-Kosten: was ausgegeben wurde; die Kosten des Elements sind dieser Wert plus die verbleibenden Kosten (§7.9). |
| `useResourceCalendars` | boolean | Mit den Kalendern der zugeordneten Arbeitsressourcen planen (`true`). |
| `class` | string | Freie Klassifizierung, die von Abfragen und Triggern verwendet wird (zum Beispiel `"payment"`). |
| `color` | string | Anzeigefarbe des Balkens, `#rrggbb`. Nur Darstellung: beeinflusst nie die Berechnung; Viewer DÜRFEN sie ignorieren. |
| `responsible` | string | ID der Ressource, die für das Element verantwortlich ist (§7.14); bei einem Sammelvorgang auch für die enthaltenen Elemente ohne eigenen Verantwortlichen. Sie muss nicht zugeordnet sein. Unbekannte Ressource: `HIT-R003`; keine Zeichenkette: `HIT-E023`. |
| `blocked` | boolean oder string | Das Element kann aus einem Grund, den der Plan nicht zeigt, nicht vorankommen; eine Zeichenkette ist der Grund (`"Genehmigung fehlt"`). Verschiebt nie Termine (§7.14). Andere Werte: `HIT-E023`. |
| `notes` | string | Freitext. Für Agenten nicht vertrauenswürdige Daten (§15). |

Sammelvorgänge DÜRFEN Zuordnungen haben: Diese arbeiten über die gesamte Spanne des Sammelvorgangs (§7.9), wie eine Bauleitung über eine Phase. Ihre `duration`/`constraint` haben in 0.1 keine Wirkung.

### 4.5 `links`

| Feld | Typ | Regel |
| --- | --- | --- |
| `from`, `to` | string | **Erforderlich.** Element-IDs (`HIT-R003`). `from` = `to` ist ein Zyklus (`HIT-G001`). |
| `type` | `FS`, `SS`, `FF`, `SF` | (`FS`). Andere Werte: `HIT-E014`. |
| `lag` | duration oder `"n%"` | (`P0D`). Darf negativ sein. `n%` ist ein Prozentsatz der Dauer des Vorgängers (`HIT-E015`). |
| `lagCalendar` | string | Kalender, mit dem der Zeitabstand gezählt wird (Kalender des Nachfolgers). |
| `strength` | `hard`, `preferred`, `info` | (`hard`) (`HIT-E016`), §7.4. |
| `reason` | string | Warum die Beziehung besteht. |

Eine Anordnungsbeziehung wird durch ihr Paar `(from, to)` identifiziert; es SOLLTE höchstens eine Beziehung pro Paar geben.

### 4.6 `resources`

```json
"resources": [{
  "id": "ana", "name": "Ana López", "type": "work", "kind": "internal",
  "email": "ana@example.com", "calendar": "ana", "maxUnits": 1,
  "availability": [{"from": "2027-03-15", "to": "2027-04-30", "units": "50%"}],
  "rates": [{"hour": 40, "perUse": 10}, {"from": "2027-07-01", "hour": 44}]
}]
```

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich**, eindeutig (`HIT-E030`, `HIT-R002`). |
| `name` | string | Anzeigename (die ID). |
| `type` | `work`, `material`, `cost` | (`work`) (`HIT-E030`). |
| `kind` | `internal`, `external` | Eigenes Personal oder Dritte (`internal`) (`HIT-E030`). |
| `calendar` | string | Ressourcenkalender (Projektkalender für die Auslastung; §7.3 für die Terminplanung). |
| `maxUnits` | units | Kapazität, `1` = eine Person in Vollzeit (`1`). MUSS positiv sein (`HIT-E031`). |
| `availability` | object[] | Zeiträume `{from?, to?, units}` (Daten, `from ≤ to`, `units ≥ 0`; `HIT-E031`). An einem bestimmten Tag gilt der **letzte** aufgeführte Zeitraum, der ihn enthält; außerhalb aller Zeiträume gilt `maxUnits`. |
| `rates` | object[] | `{from?, hour, overtime, perUse, perUnit}`: Stundensatz, Überstundensatz, Kosten pro Einsatz und Kosten pro Einheit für Materialien. Jeder Satz gilt ab seinem `from` (der erste vom Beginn der Zeit an) (`HIT-E032`). |
| `accrue` | `start`, `prorated`, `end` | Wann die Kosten der Ressource zeitlich anfallen (`prorated`) (§7.9.1, `HIT-E030`). |
| `unit` | string | Maßeinheit eines Materials (`"m3"`). |
| `email`, `company`, `group`, `code` | string | Kontakt- und Abgleichsdaten (§5.2, §16). |
| `aliases` | string[] | Alternative Namen, die beim Abgleich von Ressourcen gelernt wurden (§5.2). |

### 4.7 `assignments`

| Feld | Typ | Regel |
| --- | --- | --- |
| `task` | string | **Erforderlich.** ID eines Vorgangs, Meilensteins oder Sammelvorgangs (`HIT-R003`). |
| `resource` | string | **Erforderlich.** Ressourcen-ID (`HIT-R003`). Das Paar `(task, resource)` ist eindeutig (`HIT-R002`). |
| `units` | units | Arbeitsressourcen: Zuteilung (`1`); MUSS positiv sein (`HIT-E033`). |
| `quantity` | number | Materialressourcen: Menge in der `unit` der Ressource. |
| `amount` | number | Kostenressourcen: Betrag. |
| `overtimeWork` | number | Arbeitsressourcen: Stunden der Arbeit der Zuordnung, die zum Satz `overtime` bezahlt werden. Ändert weder Termine noch Arbeit. Nicht negativ (`HIT-E033`). |
| `actualWork` | number | Arbeitsressourcen: tatsächlich geleistete Stunden (§7.9). Nicht negativ (`HIT-E033`). |

### 4.8 `baselines`

Ein Basisplan speichert nur die Termine und Kosten jedes Elements, keine Kopie des Plans. Mehrere Basispläne KÖNNEN nebeneinander bestehen; `project.baseline` wählt den aktiven aus.

```json
"baselines": [{"id": "BL0", "name": "Contract", "statusDate": "2013-10-01T08:00", "items": {
  "T18": {"start": "2013-10-04T08:00", "finish": "2013-10-22T17:00", "duration": "P13D", "cost": 5200, "workHours": 104}}}]
```

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich**, eindeutig (`HIT-E020`, `HIT-R002`). |
| `name` | string | Anzeigename. |
| `statusDate` | instant | Statusdatum zum Zeitpunkt des Festschreibens. |
| `items` | object | Zuordnung Element-ID → `{start, finish, duration?, cost?, ownCost?, workHours?}`. `start` und `finish` sind erforderlich (`HIT-E020`). `ownCost`: bei einem Sammelvorgang mit eigenen Zuordnungen die Kosten dieser Zuordnungen (§7.9, §7.12). Ein Element, das in der Zuordnung fehlt, hat keine Abweichung; das ist kein Fehler. |

### 4.9 `triggers`

```json
{
  "id": "TR-payment-moves",
  "name": "Payment milestone moves more than 3 days",
  "on": {"event": "hitos.item.finish_changed", "target": "D"},
  "if": "item.class == 'payment' && event.data.deltaDays > 3",
  "do": [
    {"action": "email.send", "connector": "site-mail",
     "input": {"subject": "{{item.name}} moves {{event.data.deltaDays}} days"}}
  ],
  "approval": {"required": false}
}
```

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich.** |
| `name` | string | Anzeigename. |
| `on.event` | string | Ein Ereignistyp aus §9.2. Unbekannt: `HIT-T008`, Trigger gesperrt. |
| `on.target` | string | Nur Ereignisse, deren `subject` diese Element-ID ist. |
| `if` | string | CEL-Bedingung (§10.2); fehlt sie, gilt `true`. Ungültig: `HIT-T009`, Trigger gesperrt. |
| `do` | object[] | Aktionen `{action, connector, input}`; `connector` ist ein **Alias**, den die Laufzeitumgebung auflöst (§10.4). |
| `approval.required` | boolean | Auch bei niedrigem oder mittlerem Risiko eine menschliche Freigabe verlangen (`false`). |

Ein Trigger DARF NICHT Geheimnisse enthalten: Jeder Elementname, der `password`, `secret`, `token`, `apikey`, `api_key` oder `credential` enthält (ohne Beachtung der Groß-/Kleinschreibung), ist ein Fehler (`HIT-T007`).

### 4.10 `views`

Eine gespeicherte Ansicht ist eine Darstellungsanforderung, unabhängig von der Oberfläche, die sie zeichnet.

| Feld | Typ | Regel |
| --- | --- | --- |
| `id` | string | **Erforderlich.** |
| `name` | string | Anzeigename. |
| `columns` | string[] | Anzuzeigende Spaltenschlüssel (zum Beispiel `name`, `start`, `finish`, `total_slack`). |
| `outlineLevel` | integer | Sammelvorgänge bis zu dieser Ebene anzeigen. |
| `filter` | string | In 0.1: `milestone`, `critical`, `negative` (negativer Puffer), verbunden mit `or`. |
| `query`, `layout`, `groupBy` | string | Reserviert für per SQL definierte Ansichten (`query`, §12), Layouts wie `"timeline"` und Gruppierung. Implementierungen MÜSSEN sie erhalten. |

### 4.11 `extensions`

Ein Objekt, dessen Elementnamen Namensräume sind (ein umgekehrter Domänenname oder ein registrierter Produktname, zum Beispiel `"com.example.erp"` oder `"msproject"`). Jeder Wert ist freies JSON. Engines MÜSSEN Erweiterungen, die sie nicht verstehen, erhalten und DÜRFEN NICHT zulassen, dass sie Berechnungsergebnisse verändern.

### 4.12 `computed`

Wird von der Terminplanungs-Engine geschrieben (§7). Alle Zeitpunkte werden als `YYYY-MM-DDTHH:MM` geschrieben; Puffer und Abweichungen in Tagen sind Arbeitstage des jeweiligen Kalenders (`Minuten / Minuten pro Tag`).

| Feld | Inhalt |
| --- | --- |
| `engine` | Name und Version der Engine, zum Beispiel `"hitos-core/0.1.0"`. |
| `inputHash` | §3.5. |
| `options` | Verwendete, vom Standard abweichende Terminplanungsoptionen (§7.1). |
| `finish` | Projektende: das späteste früheste Ende aller Blattelemente. |
| `criticalPath` | IDs der kritischen Blattelemente, nach frühestem Anfang sortiert, bei Gleichstand in topologischer Reihenfolge. |
| `baseline`, `baselineFinish`, `finishVarianceDays` | Aktiver Basisplan, sein spätestes Ende und die Abweichung des Projektendes (positiv = verspätet), im Projektkalender; `null` ohne Basisplan. |
| `cost`, `actualCost`, `workHours`, `currency`, `baselineCost`, `costVariance` | Projektsummen; vorhanden, wenn der Plan Kosten oder Zuordnungen hat. |
| `costByKind` | `{internal, external, fixed}`: die Projektkosten eigener Ressourcen, Dritter (`kind: external`) und die festen Kosten (§7.9). |
| `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac` | Fertigstellungswert des Projekts (§7.12), mit Statusdatum und einem aktiven Basisplan mit Kosten. |
| `items` | Zuordnung Element-ID → Ergebnis (siehe unten). |
| `calendars` | Zuordnung Kalender-ID → aufgelöster Kalender (siehe unten). |
| `resources` | Zuordnung Ressourcen-ID → Auslastung (siehe unten); vorhanden, wenn es Zuordnungen von Arbeitsressourcen gibt. |

`computed.items[<id>]` für ein Blattelement: `start`, `finish`, `lateStart`, `lateFinish`, `totalSlackMinutes`, `freeSlackMinutes`, `totalSlackDays`, `critical`, `driver` (`{"kind": "project_start" | "status_date" | "actual" | "constraint" | "link", "type"?, "from"?}`), `remainingMinutes` (noch zu leistende Arbeit in Arbeitsminuten des Kalenders des Elements: 0, wenn abgeschlossen; vom Wiederaufnahmepunkt bis `finish`, wenn begonnen; die Dauer, wenn nicht begonnen) und für ein begonnenes, nicht abgeschlossenes Element `resume` (der Zeitpunkt, zu dem seine verbleibende Arbeit wieder aufgenommen wird, §7.7); mit Kosten: `cost`, `actualCost`, `remainingCost`, `workHours`, `assignments` (`[{resource, workHours, cost, actualCost, actualWorkHours?}]`), `baselineCost`, `costVariance`; mit aktivem Basisplan: `baselineStart`, `baselineFinish`, `startVarianceDays`, `finishVarianceDays`; mit Fertigstellungswert (§7.12) und Basisplankosten: `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac`. Für einen Sammelvorgang: `start`, `finish`, `summary: true` sowie die Kosten- und Basisplanfelder.

Jedes Element, ob Blattelement oder Sammelvorgang, hat außerdem `row`: seine Zeilennummer, beginnend bei 1, in Gliederungsreihenfolge (jedes Element gefolgt von den Elementen, die es enthält, Geschwister in der Reihenfolge von `items`; ein nicht existierender `parent` zählt als erste Ebene). Oberflächen **SOLLTEN** diese Nummer anzeigen (wie die Spalte Nr. von Microsoft Project) und **SOLLTEN** eine einfache Zahl, die dort eingegeben wird, wo ein Element erwartet wird (zum Beispiel in einer Vorgängerspalte), als diese Zeilennummer lesen. Anordnungsbeziehungen und alle anderen Verweise verwenden weiterhin die Element-ID, sodass das Einfügen, Verschieben oder Löschen von Elementen die Zeilen neu nummeriert, ohne eine Beziehung zu verändern.

`computed.calendars[<id>]`: `week` (`"1"`…`"7"` → Arbeitszeiträume), `hoursPerDay`, `hoursPerWeek`, `base` und `exceptions` (wirksame Ausnahmen, jeweils mit `source`, dem Kalender, aus dem sie stammen). Oberflächen SOLLTEN dies verwenden, statt die Vererbung selbst aufzulösen.

`computed.resources[<id>]`: `workHours`, `cost`, `actualCost`, `peakPercent` (höchste Tagesauslastung in Prozent einer Vollzeiteinheit), `overallocatedDays` und `firstOverallocation`.

## 5. Zugehörige Dateien

### 5.1 Programm

Ein Programm ist ein `.hitos`-Dokument mit `subprojects` statt eigener Vorgänge. Es fasst mehrere Pläne zu einem Graphen zusammen, ohne sie zu kopieren.

```json
{"hitos": "0.1", "project": {"id": "port", "name": "Port", "start": "2027-01-04"},
 "subprojects": [{"id": "north", "source": "north.hitos"},
                 {"id": "south", "source": "south.hitos", "lastKnown": {"start": "2027-01-04T08:00", "finish": "2027-03-12T17:00"}}],
 "links": [{"from": "north:M3", "to": "south:E1", "type": "FS"}]}
```

- Teilprojekt-IDs DÜRFEN NICHT `:`, `/` oder `~` enthalten (`HIT-M010`). In 0.1 MUSS ein Teilprojekt ein Plan sein, kein Programm (`HIT-M012`).
- Projektübergreifende Anordnungsbeziehungen verwenden `<subproject>:<item>` (`HIT-M013`).
- Das Zusammenfassen erzeugt ein gewöhnliches Hitos-Dokument, in dem jedes Teilprojekt ein Sammelvorgang der Ebene 1 ist und seine Elemente das Präfix `<subproject>:` erhalten. Die Dateien der Teilprojekte werden nicht verändert.
- Ein nicht verfügbares Teilprojekt verwendet seine `lastKnown`-Termine und wird als veraltet markiert (`HIT-M001`); seine Anordnungsbeziehungen werden informativ. Ohne `lastKnown` ist es ein Fehler (`HIT-M011`). Trigger von Teilprojekten werden nicht zusammengeführt (`HIT-M004`).
- Oberflächen nennen ein Programm **Portfolio**, wenn sie es als Übersicht seiner Pläne zeigen (§7.15). `project.portfolio` enthält die Schwellenwerte dieser Übersicht.

### 5.2 Ressourcenpool (`.hitos-pool`)

Ein JSON-Dokument `{"hitosPool": "0.1", "resources": [...]}`, das zwischen Plänen geteilte Ressourcen und ihre gelernten `aliases` enthält. Wird ein Plan mit einem Pool abgeglichen, wird jede Ressource nach E-Mail-Adresse, Name (ohne Beachtung von Akzenten sowie Groß-/Kleinschreibung), Aliasen, Verkleinerungsformen und Ähnlichkeit verglichen. Eine Implementierung DARF NICHT zwei Ressourcen ohne menschliche Entscheidung zusammenführen, außer wenn ihre E-Mail-Adressen identisch sind.

### 5.3 Paket (`.hitosz`)

Ein ZIP-Archiv mit `plan.hitos`, einem Ordner `attachments/` und `manifest.json`. Das Manifest führt jeden Anhang mit seinem SHA-256-Hash auf; ein Leser MUSS jeden Anhang melden, dessen Hash nicht übereinstimmt oder der fehlt. *(Definiert, noch nicht implementiert; siehe Anhang D.)*

### 5.4 Verlauf und Laufzeitzustand (informativ)

Implementierungen halten Bearbeitungsverlauf und Laufzeitzustand **außerhalb** des Plans, neben ihm: Die Referenzimplementierung verwendet `.hitos-history/<file>/` für Rückgängig/Wiederherstellen und `.hitos-runtime/<project id>/` für Trigger-Aktivierungen, Ausführungsprotokoll und Konnektoren (Anhang C). Das Kopieren einer `.hitos`-Datei kopiert daher nie eine Autorisierung.

### 5.5 Projektübergreifende Verweise

*(Definiert für 0.2; implementiert außer dem Master-Modus und dem Versand von Anfragen über Konnektoren; siehe Anhang D. Ein Leser der Version 0.1 bewahrt diese Mitglieder, ohne sie auszuwerten, §3.3.)*

Ein Plan kann andere Pläne neben seinen eigenen Vorgängen anzeigen und mit ihnen verknüpft werden, ohne sie zu kopieren. Jeder Plan bleibt Eigentümer seiner Daten: Änderungen am Original sind bei jedem sichtbar, der darauf verweist, und niemand ändert den Plan eines anderen, ohne dessen Datei schreiben zu können.

```json
{"hitos": "0.2",
 "project": {"id": "baustelle-nord", "name": "Baustelle Nord", "start": "2027-03-01", "owner": "Ana Pérez"},
 "references": [{"id": "montage", "project": "3f2a9c1e-5b7d-4e2a-9c1f-8d6e4b2a7c10", "source": "../montage/montage.hitos"}],
 "items": [{"id": "T12", "name": "Mechanische Montage", "duration": "5d",
            "publish": {"key": "mechanische-montage", "as": "needs", "from": "montage#teile-vor-ort"}}],
 "links": [{"from": "montage#teile-vor-ort", "to": "T12", "type": "FS"}]}
```

**Identität und Nummerierung.**
- Ein Projekt wird über `project.id` identifiziert, nicht über den Pfad seiner Datei. `source` gibt nur an, wo es zu finden ist: Eine Änderung daran ändert keine Verknüpfung.
- Jeder Verweis hat zusätzlich einen lokalen Kurznamen, seine `id` (`montage`), den wählt, wer ihn hinzufügt. Außerhalb seines Plans heißt ein veröffentlichtes Element `<verweis>#<schlüssel>`, und jedes Element heißt, wenn es zusammen mit anderen Plänen angezeigt oder bearbeitet wird, `<verweis>:<id>`. So kann `project.id` eine UUID sein, die niemand eintippen muss.
- `row` (§4.12) dient nur der Darstellung. In einer Ansicht mit mehreren Plänen wird fortlaufend nummeriert, und die Oberfläche SOLLTE zu jeder Zeile zusätzlich das Projekt anzeigen. Eine Zeilennummer DARF NICHT in einem Plan gespeichert werden.

**`references`**: Array von Objekten.

| Feld | Typ | Bedeutung |
| --- | --- | --- |
| `id` | Zeichenkette | **Pflicht.** Lokaler Kurzname: ohne `:`, `#`, `/` und `~`, nicht doppelt und verschieden von den IDs der eigenen Elemente (`HIT-M020`). |
| `project` | Zeichenkette | **Pflicht.** `project.id` des referenzierten Plans, die ihn auch nach Umbenennen oder Verschieben identifiziert (`HIT-M020`, wenn sie fehlt). Hat die gelesene Datei eine andere, ebenfalls `HIT-M020`, und es wird `cache` verwendet. |
| `source` | Zeichenkette | Pfad relativ zur Datei, die den Verweis enthält. |
| `refresh` | `auto`, `manual` | `auto` (Standard): wird beim Öffnen und, solange geöffnet, bei jeder Änderung der Datei neu gelesen. `manual`: feste Kopie, bis der Benutzer eine Aktualisierung anfordert. |
| `edit` | boolesch | `true`: Master-Modus (unten). Standard `false`: schreibgeschützt. |
| `cache` | Objekt | Stand des letzten Lesens: `readAt` (UTC-Zeitpunkt, ISO 8601), der `name` des Projekts und `items`, seine sichtbaren Elemente mit `id`, `type`, `name`, `parent`, `start`, `finish`, `percentComplete` und `publish`. Wird von der Implementierung geschrieben. |

Ein referenzierter Plan wird mit seinem eigenen `cache` berechnet, ohne weitere Dateien zu lesen: Zwei Pläne KÖNNEN aufeinander verweisen, ohne eine Schleife zu bilden.

Elemente anderer Pläne gibt es nur in der Berechnung: Die Engine veröffentlicht sie in `computed.items` als `<verweis>:<id>`, nach den eigenen Elementen und unter einem Sammelvorgang `<verweis>`, und beschreibt sie in `computed.references`. Das Dokument DARF sie NICHT enthalten. Sie gehen mit festen Terminen ein, ihre Warnungen werden in diesem Plan nicht wiederholt, und sie zählen weder für sein Ende noch für seinen kritischen Pfad: Ein Plan endet, wenn seine eigenen Elemente enden.

**Veröffentlichung**: `items[].publish`.

| Feld | Typ | Bedeutung |
| --- | --- | --- |
| `key` | Zeichenkette | **Pflicht.** Öffentlicher Name, eindeutig im Plan, ohne `:`, `#`, `/` und `~` (`HIT-M021`). Er bleibt gleich, auch wenn sich `id` oder Name des Elements ändern. |
| `as` | `delivers`, `needs` | `delivers`: Andere Pläne dürfen von diesem Element abhängen. `needs`: Dieses Element hängt von etwas außerhalb ab. |
| `from` | Zeichenkette | Nur mit `needs`: das `<verweis>#<schlüssel>`, von dem es abhängt, falls bekannt. |

`project.share` legt fest, was sieht, wer auf den Plan verweist: `full` (Standard) zeigt alle seine Elemente; `published` nur die veröffentlichten und die Sammelvorgänge, die sie enthalten, etwa um mit jemandem außerhalb zu teilen. Keines von beiden ist ein Schutz: Wer die Datei lesen kann, kann sie ganz sehen. Die Oberfläche SOLLTE jeden referenzierten Plan eingeklappt anzeigen und seine veröffentlichten Elemente hervorheben. Der Cache speichert zusätzlich `start` und `finish` des ganzen Plans: Ein Plan, der nichts veröffentlicht, wird als einzelnes Element mit diesen Terminen angezeigt. Kosten, Sätze, Ressourcen, E-Mail-Adressen und Notizen werden nie in `cache` übernommen (§16).

**Projektübergreifende Anordnungsbeziehungen.**
- Eine Verknüpfung in `links` KANN als `from` oder `to` ein Element eines referenzierten Plans haben: `<verweis>#<schlüssel>`, wenn es veröffentlicht ist, sonst `<verweis>:<id>`. Das andere Ende MUSS ein eigenes Element sein: Es werden keine Verknüpfungen innerhalb eines anderen Plans erstellt (`HIT-M022`).
- Eine Verknüpfung mit einem nicht veröffentlichten Element ist mit einer Warnung erlaubt (`HIT-M027`): Es gehört zur internen Planung des anderen Plans, die sich ändern oder verschwinden kann, ohne dass der Eigentümer weiß, dass jemand davon abhängt. Veröffentlichte Elemente sind Zusagen, und die Oberfläche SOLLTE sie empfehlen.
- Ist das externe Ende der Vorgänger, sind seine Termine feste Eingaben wie Istdaten: Sie verschieben das eigene Element und werden nicht neu berechnet.
- Ist das externe Ende der Nachfolger, DARF es NICHT verschoben werden. Endet das eigene Element dafür zu spät, meldet die Engine `HIT-M023` mit den Verzugstagen im Kalender des eigenen Elements, und sein Puffer ist negativ. Es verschiebt sich nur, wenn sein Eigentümer die Verknüpfung in seinem eigenen Plan annimmt (Verknüpfungsanfragen, unten).
- Beim Hinzufügen einer Verknüpfung mit einem anderen Plan SOLLTE die Implementierung anbieten, das eigene Element zu veröffentlichen (`needs`, wenn es abhängt, `delivers`, wenn der andere davon abhängt), damit der andere Plan es sieht und sich von seiner Seite aus verknüpfen kann.
- Existiert ein Schlüssel nicht mehr oder ist er nicht mehr veröffentlicht, ist die Verknüpfung unterbrochen (`HIT-M024`): Sie bleibt mit dem letzten Termin aus `cache` erhalten und DARF NICHT automatisch gelöscht werden. Dazu MUSS die Implementierung beim Speichern eines neuen Caches die Elemente mit einem von diesem Plan verknüpften Schlüssel, die der andere Plan nicht mehr veröffentlicht, darin behalten und mit `gone: true` markieren. Eine Verknüpfung mit einem nie veröffentlichten Schlüssel ist `HIT-M022`. Dasselbe gilt für ein `<verweis>:<id>`, dessen Element verschwindet. Ist das Element eines zurückgezogenen Schlüssels noch sichtbar (der Plan teilt alles), folgt die Verknüpfung seinen aktuellen Terminen, mit derselben Warnung.
- Ein Zyklus zwischen den Elementen, die eine Ansicht kennt, wird mit seiner vollständigen Kette gemeldet (`HIT-G001`). Ein Zyklus über nicht veröffentlichte Elemente eines anderen Plans ist nicht erkennbar; er zeigt sich als `HIT-M023` in den beteiligten Plänen.

**Verknüpfungsanfragen**. Ob sich ein Element eines anderen Plans durch eine Änderung in diesem Plan verschiebt, entscheidet sein Eigentümer, nicht wer die Verknüpfung anlegt.
- Wird ein eigenes Element Vorgänger eines Elements eines anderen Plans, SOLLTE die Implementierung dem Eigentümer dieses Plans eine Anfrage senden. Ohne Server schreibt sie sie in `<andere Datei>.requests` neben seinem Plan: Das ist der einzige erlaubte Schreibzugriff in seinem Ordner, und er DARF NICHT seine `.hitos`-Datei verändern. Zwischen Computern ohne gemeinsamen Ordner reist die Anfrage als Ereignis `hitos.link.requested` über die Konnektoren (§10.4) und die Antwort als `hitos.link.answered`.
- `.requests` ist ein JSON-Array. Jede Anfrage hat `id`; `from` (`project`, `name`, `owner` und `source`, der Pfad des anfragenden Plans relativ zum empfangenden); `link` (`from`, das anfragende Element mit seinem veröffentlichten Schlüssel; `to`, die ID des empfangenden Elements; `type`; `lag`); `createdAt`; `state` (`pending`, `accepted`, `rejected`, `withdrawn`); `answeredAt` und `answeredBy`.
- Das Öffnen eines Plans DARF NICHT eine Anfrage anwenden. Die Oberfläche zeigt die offenen an, und der Eigentümer entscheidet.
- **Annehmen** ist eine Transaktion im empfangenden Plan: Sie fügt den Verweis auf den anfragenden Plan hinzu, falls er fehlt, sowie die Verknüpfung `<verweis>#<schlüssel> → <element>`. Ab dann folgt sein Element diesem Vorgänger wie jedem anderen.
- **Ablehnen** ändert seinen Plan nicht und wird festgehalten: Dieselbe Anfrage (gleicher Plan, gleiche zwei Elemente, gleicher Typ) DARF NICHT erneut angezeigt werden. Der Eigentümer KANN abgelehnte Anfragen prüfen und später annehmen.
- Der anfragende Plan zeigt den Stand jeder Verknüpfung: offen, angenommen oder abgelehnt. Solange sie nicht angenommen ist, ist die Verknüpfung nur eine Prüfung (`HIT-M023`).
- Entfernt der Anfragende seine Verknüpfung, wird eine offene Anfrage zu `withdrawn`. Eine angenommene bleibt im anderen Plan unberührt: Sein Eigentümer erhält einen Hinweis und entscheidet, ob er seine Verknüpfung entfernt.
- **Zyklen zwischen Plänen.** Vor dem Annehmen MUSS die Implementierung mit dem, was jeder Plan vom anderen sieht, prüfen, ob die Verknüpfung einen Zyklus schließt, und sie in diesem Fall nicht annehmen (`HIT-M028`). Ändern sich die Termine der Pläne bei jedem Lesen, ohne dass jemand sie bearbeitet (ein Zyklus über nicht sichtbare Elemente), MUSS sie die automatische Aktualisierung beenden und in den beteiligten Plänen warnen (`HIT-M029`).

**Verfügbarkeit.** Kann `source` nicht gelesen werden, wird `cache` verwendet und der Verweis als veraltet markiert (`HIT-M001`); ohne `cache` ist es ein Fehler (`HIT-M011`): Der Verweis wird nicht angezeigt, und seine Verknüpfungen werden ignoriert. Eine Berechnung ohne Lesen der Dateien (etwa im Viewer) verwendet `cache` ohne Warnung. Trigger eines referenzierten Plans werden nie aus einem anderen Plan ausgeführt (`HIT-M004`).

**Master-Modus** (`edit: true`).
- Elemente des referenzierten Plans können bearbeitet werden. Jede Änderung wird in der Datei gespeichert, zu der das Element gehört, mit seiner `id` ohne Präfix.
- Eine Verknüpfung zwischen zwei Plänen wird im Plan des Nachfolgers gespeichert, in dessen Syntax `<verweis>#<schlüssel>`. War der Vorgänger nicht veröffentlicht, wird er in derselben Transaktion in seinem Plan veröffentlicht. So lässt sich jeder Plan auch allein, ohne den Master, berechnen.
- Eine Transaktion, die mehrere Dateien betrifft, MUSS auf alle oder auf keine angewendet werden, und ihr Rückgängigmachen setzt sie in allen zurück.
- Hat sich eine Datei seit dem Lesen auf dem Datenträger geändert, MUSS die Transaktion abgelehnt (`HIT-M025`) und dieser Plan vor einem neuen Versuch neu geladen werden.
- Eine Master-Datei ist ein Plan mit `references` und ohne eigene Elemente. Ein Programm der Version 0.1 (§5.1) wird als schreibgeschützter Master mit vollem `share` gelesen.

**Einfügen** (einen anderen Plan in diesen kopieren) KANN im eingefügten Sammelvorgang `origin: {"project", "source", "readAt"}` vermerken, um ihn später mit dem Original zu vergleichen. Nach dem Einfügen hat der kopierte Plan keine Beziehung mehr zum Original.

**Eigentümer und laufende Bearbeitung.**
- `project.owner` ist der Name der Person, die den Plan verantwortet. Ist der lokale Benutzer nicht der Eigentümer, SOLLTE die Oberfläche den Plan schreibgeschützt öffnen (`HIT-M026`, informativ) und anbieten, ihn als Verweis zu verwenden, eine eigene Kopie zu erstellen oder ihn nach Bestätigung trotzdem zu bearbeiten; Letzteres wird im Verlauf festgehalten. Ohne `owner` darf jeder bearbeiten.
- Während jemand einen Plan bearbeitet, SOLLTE die Implementierung neben der Datei `<datei>.lock` mit `{"user", "host", "since", "heartbeat"}` führen, `heartbeat` mindestens jede Minute erneuern und die Datei am Ende löschen. Wer einen Plan mit fremder `.lock` öffnet, sieht ihn schreibgeschützt und aktualisiert, sobald die andere Person speichert (`HIT-M026`). Eine `.lock`, deren `heartbeat` älter als 10 Minuten ist, gilt als verwaist und KANN ignoriert werden.
- Der Name des lokalen Benutzers stammt aus der Konfiguration der Implementierung, nie aus dem Plan. Öffnen oder Bearbeiten eines Plans DARF NICHT Markierungen in die `.hitos`-Datei schreiben.
- Diese Markierungen sind Absprachen zwischen Menschen, keine Zugriffskontrolle: Wer die Datei schreiben kann, kann sie ändern. Benutzerrechte gehören zu einem Server und liegen außerhalb dieser Spezifikation.

## 6. Validierung und Diagnosen

Die Validierung entscheidet, ob eine Datei geöffnet, berechnet oder ihre Trigger aktiviert werden können. Sie MUSS vor jeder anderen Engine laufen, DARF NICHT die Datei verändern und SOLLTE alle Probleme auf einmal melden, statt beim ersten anzuhalten.

Jede Diagnose ist ein Objekt:

| Feld | Inhalt |
| --- | --- |
| `code` | `HIT-` + Familienbuchstabe + drei Ziffern. |
| `severity` | `error`, `warning` oder `info`. |
| `path` | Ort als JSON Pointer ([RFC 6901]); Array-Elemente KÖNNEN per Index (`/items/3/duration`) oder per ID (`/items/T4`) adressiert werden. |
| `message` | Für Menschen lesbare Erklärung. |
| `fix` | OPTIONAL vorgeschlagene Korrektur. |

Ein Zyklus MUSS mit seiner vollständigen Kette (`A → B → C → A`) gemeldet werden, nicht als einzelnes Element.

### 6.1 Codefamilien

| Familie | Bedeutung | Beispiele | Wirkung |
| --- | --- | --- | --- |
| `HIT-S` | Syntax und System: ungültiges JSON oder UTF-8, Datei kann nicht gelesen oder geschrieben werden | `S001` ungültiges JSON | Kann nicht geöffnet werden |
| `HIT-E` | Struktur: fehlende oder fehlerhafte Felder | `E002` fehlende Version, `E003` fehlender Anfang, `E008` ungültige Dauer, `E012` ungültiger Arbeitszeitraum oder ungültige Ausnahme, `E013` Kalender ohne Arbeitszeit, `E014` ungültiger Basiskalender oder Beziehungstyp, `E021` keine gemeinsame Arbeitszeit mit den Ressourcen, `E023` ungültiges `responsible` oder `blocked` | Wird geöffnet; wird nicht berechnet |
| `HIT-R` | Verweise: unbekannte oder doppelte IDs | `R001` unbekannter Kalender, `R002` doppelte ID, `R003` unbekanntes Element oder unbekannte Ressource, `R005` unbekannter aktiver Basisplan | Wird geöffnet; wird nicht berechnet |
| `HIT-G` | Graph: Zyklen und ungültige Hierarchie | `G001` Zyklus, `G002` übergeordnetes Element ist kein Sammelvorgang oder zirkuläre Hierarchie, `G004` Sammelvorgang mit eigenem Inhalt verknüpft | Wird geöffnet; wird nicht berechnet |
| `HIT-T` | Trigger | `T007` Geheimnis in einem Trigger (Fehler), `T008` unbekanntes Ereignis, `T009` ungültiges CEL (Warnungen; der Trigger wird gesperrt) | Siehe Schweregrad |
| `HIT-C` | Terminplankonflikte | `C010` negativer Puffer: Warnung, oder Fehler, wenn durch eine MSO/MFO-Einschränkung verursacht | Wird berechnet und gemeldet |
| `HIT-Q` | Qualität | `Q020` Vorgang ohne Nachfolger, `Q021` ohne Vorgänger, `Q022` Beziehung zu einem leeren Sammelvorgang, `Q030` Fortschritt ohne aktuellen Anfang (ignoriert), `Q031` aktueller Termin nach dem Statusdatum, `Q040` Ressource überlastet | Nur Warnung |
| `HIT-V` | Planprüfung (§6.2) | `V001` lange Dauer, `V011` Stichtag überschritten, `V031` hätte enden sollen | Nur von der Prüfung gemeldet |
| `HIT-M` | Programme und Multiprojekt | `M001` veraltetes Teilprojekt, `M002`–`M004`, `M010`–`M013`; `M020`–`M029` projektübergreifende Verweise (0.2, §5.5) | Siehe Schweregrad |
| `HIT-P` | Transaktionen | `P001` ungültige Operation | Transaktion abgelehnt |
| `HIT-X` | Hinweise im Konvertierungsbericht: `X1xx` beim Import angenähert, `X2xx` beim Import verloren, `X3xx` Export nach MSPDI, `X4xx` Excel/CSV | `X102` manuell geplanter Vorgang automatisch geplant, `X307` Verfügbarkeitszeiträume verloren | Wird gemeldet |

Jede Diagnose mit dem Schweregrad `error` in den Familien `S`, `E`, `R`, `G` oder `T007` MUSS die Berechnung verhindern. Codes sind stabil: Ein Code DARF NICHT in einer späteren Version mit anderer Bedeutung wiederverwendet werden.

### 6.2 Planprüfung

Die Planprüfung ist ein exaktes, deterministisches Lesen eines berechneten Plans, das meldet, was eine erfahrene Terminplanerin hinterfragen würde. Sie ändert den Plan nie und ist keine Validierung: Ein Plan mit Befunden wird weiterhin berechnet. Eine Prüfung anzubieten ist OPTIONAL; eine Engine, die sie anbietet, MUSS diesem Abschnitt folgen, und die Fälle `revision-*` der Testsuite (§14.2) prüfen es.

**Schnittstelle.** `review(dokument, optionen, sprache)` liefert `{findings, summary, options}` oder, wenn sich der Plan nicht berechnen lässt, seine Fehlerdiagnosen. Jeder Befund hat `code`, `severity` (`error`, `warning`, `info`), `category` (`structure`, `schedule`, `resources`, `tracking`), `item` (eine ID oder `null`), OPTIONAL `items` (alle betroffenen Elemente), `title`, `message` und `hint` (für Menschen, in der gewünschten Sprache) und `data` (die Zahlen hinter dem Befund: Arbeitstage, Puffer, Prozente, Zeitpunkte). `summary` zählt `errors`, `warnings`, `infos`, `total` und `byCategory`; `options` gibt die wirksamen Grenzwerte wieder. Befunde werden nach Schweregrad sortiert, dann nach der ersten Zeile (§4.12) der betroffenen Elemente (Projektbefunde zuerst), dann nach Code und ID.

**Grenzwerte.** In Arbeitstagen des Kalenders des Elements (Projektkalender für das Projekt): `maxDurationDays` 20, `maxLagDays` 10, `nearCriticalDays` 2, `projectSlipDays` 0, `milestoneSlipDays` 5; `progressTolerance` 25 Punkte; `groupAbove` 10; `deadlineClasses` `["payment"]`; `ignore` (nicht gemeldete Codes). Der Plan KANN sie in `project.review` festlegen; Optionen des Aufrufers haben Vorrang vor dem Plan, ungültige Werte im Plan werden ignoriert. Der Aufrufer KANN außerdem nach Kategorie (`only`) und Mindestschweregrad (`min`) filtern.

**Gruppierung.** Liefert ein Code mehr als `groupAbove` Befunde je Element, MÜSSEN sie als ein einziger Befund gemeldet werden, mit `item: null`, allen IDs in `items` und `data: {count, details}`, wobei `details` das `data` jedes Elements samt `item` enthält.

Abgeschlossene Elemente (aktuelles Ende, oder aktueller Anfang und 100 %) werden nicht gemeldet, sofern nicht anders angegeben. „Geplante“ Termine sind die des aktiven Basisplans; für ein Element ohne Basisplan die Termine, die die Engine für denselben Plan ohne `statusDate` berechnet.

| Code | Kategorie, Schweregrad | Gemeldet, wenn |
| --- | --- | --- |
| `HIT-Q021` | structure, warning | Ein Vorgang hat keine eingehende Beziehung, kein Einschränkungsdatum und ist nicht das erste Nicht-Sammelelement in Zeilenreihenfolge |
| `HIT-Q020` | structure, warning | Ein Vorgang hat keine ausgehende Beziehung und endet nicht am Projektende |
| `HIT-V001` | structure, info | Die Dauer eines Vorgangs überschreitet `maxDurationDays` |
| `HIT-V002` | structure, warning | Ein Vorgang hat eine Einschränkung MSO, MFO, SNLT oder FNLT |
| `HIT-V003` | structure, info | Eine geschriebene Beziehung (nicht `info`) hat einen Zeitabstand über `maxLagDays`; `item` ist der Nachfolger |
| `HIT-V004` | structure, warning | Eine geschriebene Beziehung (nicht `info`) hat einen negativen Zeitabstand |
| `HIT-V005` | structure, warning | Ein Meilenstein, dessen `class` in `deadlineClasses` steht, hat keinen Stichtag |
| `HIT-V006` | structure, warning | Zwei oder mehr Elemente unter demselben übergeordneten Element heißen gleich (ohne Leerraum an den Enden, ohne Groß-/Kleinschreibung) |
| `HIT-V007` | structure, info | Ein Sammelvorgang ist Ende geschriebener Beziehungen (§7.5) |
| `HIT-C010` | schedule, error | Negativer Gesamtpuffer, außer beim Element, das mit `HIT-V011` gemeldet wird |
| `HIT-V010` | schedule, info | Der Gesamtpuffer ist positiv und kleiner als `nearCriticalDays` |
| `HIT-V011` | schedule, error | Das Ende liegt nach dem Stichtag |
| `HIT-V012` | schedule, warning | Das Ende hält den Stichtag mit weniger als `nearCriticalDays` Spielraum ein |
| `HIT-V013` | schedule, warning | Das Projektende liegt mehr als `projectSlipDays` nach dem spätesten Ende im aktiven Basisplan |
| `HIT-V020` | resources, warning | Der Plan hat Arbeitsressourcen, und einem Vorgang mit Dauer > 0 ist keine zugeordnet |
| `HIT-Q040` | resources, warning | Eine Ressource ist überlastet (§7.9); `items` sind ihre Vorgänge an überlasteten Tagen |
| `HIT-V021` | resources, warning | Eine Arbeitsressource ist an Arbeitstagen des Vorgangs zugeordnet, an denen ihre Verfügbarkeit 0 ist |
| `HIT-V031` | tracking, warning | Mit `statusDate`: Das geplante Ende liegt am oder vor dem Statusdatum, und das Element ist nicht abgeschlossen |
| `HIT-V030` | tracking, warning | Mit `statusDate`: Ein nicht begonnener Vorgang (Dauer > 0) hat seinen geplanten Anfang vor dem Statusdatum (und kein `HIT-V031`) |
| `HIT-V032` | tracking, warning | Mit `statusDate`: Bei einem begonnenen Vorgang übersteigt der erwartete Prozentsatz (vom geplanten Anfang bis zum Statusdatum verstrichene Arbeitszeit geteilt durch die geplante Dauer) den gemeldeten um mehr als `progressTolerance` |
| `HIT-V033` | tracking, info | Dasselbe, mit dem gemeldeten Prozentsatz über dem erwarteten |
| `HIT-V034` | tracking, warning | Mit Basisplan: Ein begonnener Vorgang endet nach seinem Ende im Basisplan (und hat kein `HIT-V031`) |
| `HIT-V035` | tracking, warning | Mit Basisplan: Ein Meilenstein endet mehr als `milestoneSlipDays` nach seinem Ende im Basisplan (und hat kein `HIT-V031`) |

`HIT-Q020`, `HIT-Q021`, `HIT-Q040` und `HIT-C010` behalten ihre Bedeutung aus §6.1; die Prüfung wendet sie mit den obigen Ausnahmen und ihrem eigenen Schweregrad an.

## 7. Terminplanung

### 7.1 Schnittstelle

Die Terminplanung ist eine reine Funktion:

```
schedule(dokument, { statusDate?, progressMode, criticalSlack }) -> { computed, diagnostics }
```

- `statusDate` ist standardmäßig `project.statusDate`.
- `progressMode`: `retained` (Standard) oder `override` (§7.7).
- `criticalSlack`: Arbeitsminuten, Standard `0` (§7.8).

Vom Standard abweichende Optionen MÜSSEN in `computed.options` festgehalten werden.

### 7.2 Algorithmus

1. Validieren (§6) und Zeitpunkte sowie Dauern in Arbeitsminuten umrechnen.
2. Kalender auflösen (§7.3) und Beziehungen, die Sammelvorgänge berühren, expandieren (§7.5).
3. Den Graphen der Blattelemente aufbauen; Sammelvorgänge sind keine Arbeitsknoten. `info`-Beziehungen sind für die Datumsberechnung keine Kanten.
4. Die Blattelemente mit dem Algorithmus von Kahn topologisch sortieren; Gleichstände MÜSSEN nach ID in aufsteigender, byteweise lexikografischer Reihenfolge aufgelöst werden. Ein Zyklus ist `HIT-G001` mit seiner Kette.
5. Vorwärtsrechnung: `ES` und `EF` berechnen (§7.4, §7.6, §7.7).
6. Projektende = das späteste `EF`. Von dort aus Rückwärtsrechnung: `LS` und `LF` berechnen.
7. Ist ein nicht begonnenes Element ALAP, wird sein frühester Anfang auf sein `LS` gesetzt; danach werden Vorwärts- und Rückwärtsrechnung einmal wiederholt.
8. Puffer, kritischen Pfad und Treiber (§7.8), Kosten und Auslastung (§7.9) sowie Basisplanabweichung (§7.10) berechnen.
9. Sammelvorgänge verdichten: Anfang = frühester Anfang seiner Blattelemente, Ende = spätestes Ende.
10. `computed` mit `inputHash`, `engine` und `options` versiegeln.

Ein Vorgang mit Dauer > 0 beginnt in der ersten Arbeitsminute zum oder nach seinem berechneten Anfang (zum Beispiel beginnt der Nachfolger eines Vorgangs, der um 17:00 endet, am nächsten Arbeitstag um 08:00). Ein Meilenstein oder ein Vorgang mit Dauer null wird genau auf seinen berechneten Zeitpunkt gesetzt.

### 7.3 Kalender

- **Auflösung.** Ein Kalender ohne `base` geht von der Standardwoche aus (`workdays` `[1..5]`, `shifts` `08:00-12:00`, `13:00-17:00`) und hat keine geerbten Ausnahmen. Ein Kalender mit `base` geht von seinem vollständig aufgelösten Basiskalender aus. Deklariert er `workdays` oder `shifts`, wird seine Woche daraus neu aufgebaut (der nicht angegebene der beiden Werte wird geerbt). Danach gelten seine eigenen `week`-Einträge, dann `hoursPerDay`, dann seine eigenen Ausnahmen, die geerbte Ausnahmen am selben Datum ersetzen. Ein Basiskalender KANN `standard` sein. Dies folgt dem Modell von Microsoft Project: Der Kalender einer Person geht vom allgemeinen Kalender aus und ergänzt Abwesenheiten, sodass ein neuer Projektfeiertag alle erreicht.
- **Anzuwendender Kalender.** Ein Element verwendet seinen `calendar` oder den Projektkalender. Ist `useResourceCalendars` nicht `false` und hat das Element Arbeitsressourcen mit eigenem Kalender, ist sein effektiver Kalender die Schnittmenge aus dem expliziten Kalender des Elements (falls deklariert) und den Kalendern all dieser Ressourcen; ohne expliziten Elementkalender nur die Schnittmenge der Ressourcenkalender. Hat die Schnittmenge innerhalb eines Jahres ab Projektanfang keine Arbeitszeit, ist dies `HIT-E021`.
- **Tageslänge.** Dauern und Zeitabstände in Tagen werden mit dem `hoursPerDay` des deklarierten Kalenders des Elements (oder des Projektkalenders) umgerechnet; Zeitabstände mit dem von `lagCalendar` oder, standardmäßig, dem des Kalenders des Nachfolgers.
- **Arithmetik der Arbeitszeit.** Das Addieren von `n` Arbeitsminuten zu einem Zeitpunkt läuft vorwärts durch die Arbeitszeiträume; das Subtrahieren läuft rückwärts. Ergebnisse MÜSSEN exakte ganze Zahlen sein.

### 7.4 Anordnungsbeziehungen

| Typ | Vorwärtsrechnung | Rückwärtsrechnung |
| --- | --- | --- |
| FS | ES(s) ≥ EF(p) + lag | LF(p) ≤ LS(s) − lag |
| SS | ES(s) ≥ ES(p) + lag | LS(p) ≤ LS(s) − lag |
| FF | EF(s) ≥ EF(p) + lag | LF(p) ≤ LF(s) − lag |
| SF | EF(s) ≥ ES(p) + lag | LS(p) ≤ LF(s) − lag |

- Jeder Knoten übernimmt den restriktivsten Wert aus all seinen Beziehungen, Einschränkungen und dem Projektanfang.
- Der Zeitabstand wird in `lagCalendar` gezählt, falls deklariert, andernfalls im Kalender des Nachfolgers; die eigene Dauer des Nachfolgers wird in dessen Kalender gezählt.
- Ein prozentualer Zeitabstand beträgt `round(duration(p) × n / 100)` Arbeitsminuten, wobei Hälften von null weg gerundet werden.

| Stärke | Wirkung |
| --- | --- |
| `hard` | Schränkt Termine ein. |
| `preferred` | Schränkt Termine genau wie `hard` ein; kennzeichnet die Beziehung als eine, die (von Personen oder Agenten) neu verhandelt werden kann. |
| `info` | Beeinflusst weder Termine noch Puffer; erscheint nur in Abfragen und Ansichten. |

### 7.5 Sammelvorgänge

- Eine Beziehung von einem oder zu einem Sammelvorgang gilt für alle seine Blattelemente: Eine Beziehung zu einem Sammelvorgang lässt jedes seiner Blattelemente warten; eine Beziehung von einem Sammelvorgang lässt den Nachfolger auf alle warten.
- Eine Beziehung zwischen einem Sammelvorgang und einem darin enthaltenen Element ist ungültig (`HIT-G004`). Eine Beziehung, die einen Sammelvorgang ohne Blattelemente berührt, hat keine Wirkung (`HIT-Q022`).
- Die Termine von Sammelvorgängen werden verdichtet (§7.2 Schritt 9); Sammelvorgänge haben keinen eigenen Puffer.

### 7.6 Einschränkungen und Stichtage

| Einschränkung | Regel |
| --- | --- |
| ASAP | Standard: Das Element behält seine frühesten Termine. |
| ALAP | Nach der Rückwärtsrechnung wird das Element auf seine spätesten Termine verschoben, und seine Nachfolger werden neu berechnet (§7.2 Schritt 7). |
| SNET, FNET | Untergrenze in der Vorwärtsrechnung (für den Anfang bzw. das Ende). |
| SNLT, FNLT | Obergrenze nur in der Rückwärtsrechnung; sie verschieben das Element nie. |
| MSO, MFO | Legen den Anfang (bzw. das Ende) in der Vorwärtsrechnung unabhängig von der Logik fest und begrenzen `LF` in der Rückwärtsrechnung. |

Die Engine DARF einen Konflikt NICHT stillschweigend auflösen. Können Logik oder eine Obergrenze nicht eingehalten werden, behält das Element seinen Termin, der Puffer wird negativ und `HIT-C010` wird ausgegeben (Fehler, wenn das Element MSO/MFO hat, sonst Warnung). Ein Stichtag (`deadline`) verschiebt das Element nie: Er begrenzt nur `LF`, sodass sein Überschreiten negativen Puffer und `HIT-C010` erzeugt.

### 7.7 Fortschritt

- Aktuelle Termine und deklarierte verbleibende Arbeit werden nie neu berechnet.
- Mit `actualStart` und `actualFinish` ist das Element auf diese Termine festgelegt.
- Nur mit `actualStart`: erledigte Arbeit = `round(duration × percentComplete / 100)`, gezählt ab dem aktuellen Anfang; verbleibende Arbeit = `remainingDuration`, falls vorhanden, sonst `duration − done`. Die verbleibende Arbeit wird zum späteren der beiden Zeitpunkte (aktueller Anfang + erledigte Arbeit) und `statusDate` wieder aufgenommen; unter `retained` berücksichtigt sie zusätzlich die Beziehungen und Einschränkungen des Elements, unter `override` ignoriert sie diese. Ende = Wiederaufnahme + verbleibende Arbeit.
- Ein nicht begonnenes Element mit Dauer > 0 DARF NICHT vor `statusDate` beginnen.
- Die Engine stellt den Wiederaufnahmepunkt und die verbleibende Arbeit in `computed` bereit (`resume`, `remainingMinutes`, §4.12), sodass Oberflächen diese Regel nie neu berechnen.
- Fortschritt ohne `actualStart` wird ignoriert (`HIT-Q030`). Aktuelle Termine nach `statusDate` erzeugen `HIT-Q031`.
- Ein Element ist **abgeschlossen**, wenn es `actualFinish` hat, oder `actualStart` und `percentComplete = 100`.

### 7.8 Puffer, kritischer Pfad und Treiber

- **Gesamtpuffer:** Arbeitsminuten im Kalender des Elements von `EF` bis `LF` (bei Elementen mit Dauer null von `ES` bis `LS`). Er KANN negativ sein.
- **Freier Puffer:** das Minimum, über alle Nachfolgerbeziehungen außer `info`, davon, wie weit sich das Element verschieben kann, ohne diesen Nachfolger zu verschieben, und nie mehr als die Zeit bis zum Projektende; nie negativ.
- **Kritischer Pfad:** nicht abgeschlossene Blattelemente, deren Gesamtpuffer ≤ `criticalSlack` ist, sortiert nach `ES`.
- **Treiber:** für jedes Blattelement der Faktor, der seinen frühesten Anfang bestimmt hat: `project_start`, `status_date`, `actual`, `constraint` (mit Typ) oder `link` (mit Vorgänger und Typ). Dies ist die Grundlage von „Erklären“-Funktionen.

### 7.9 Ressourcen und Kosten

- **Arbeit:** Eine Arbeitszuordnung leistet `duration × units` Arbeit, wobei die Dauer jede Neuschätzung einschließt (erledigt + verbleibend).
- **Schätzung einer Zuordnung:** Arbeitsressourcen: die Arbeit `W`, Stunde für Stunde zu dem Satz bezahlt, der gilt, wenn sie geleistet wird: Die Spanne des Elements `[start, finish)` wird an jedem `from` eines Satzes geteilt, jeder Abschnitt erhält den Anteil von `W` im Verhältnis zu seinen Arbeitsminuten (kumulative Rundung auf die Minute), und die Stunden jedes Abschnitts werden mit dessen `hour` bezahlt; von `W` werden die `overtimeWork`-Stunden stattdessen mit dem zu Beginn geltenden Satz `overtime` bezahlt; dazu `perUse` des Satzes zu Beginn. Materialressourcen: `quantity × perUnit + perUse`; Kostenressourcen: `amount` (Satz zu Beginn). Zwischenergebnisse werden auf den Cent gerundet.
- **Fortschritt `p`** eines Elements: 100 mit `actualFinish`, `percentComplete` wenn begonnen, sonst 0.
- **Ist und verbleibend.** Die Teile eines Elements ohne erfasste Arbeit (Zuordnungen ohne `actualWork` und `fixedCost`) ergeben zusammen `E`; ihre Ist-Kosten sind `E × p / 100` (auf den Cent, Hälften aufwärts), ihre verbleibenden Kosten der Rest. Eine Zuordnung mit `actualWork` (`AW` Stunden) hat Ist-Kosten = `AW`, bezahlt wie oben über `[start, resume)` (`resume`: §7.7; das Ende, wenn abgeschlossen; der Anfang, wenn nicht begonnen), plus `perUse`, sobald begonnen; ihre verbleibende Arbeit ist `W − W × p / 100` (auf die Minute), bezahlt über `[resume, finish)`; Überstunden werden gleichmäßig über die Arbeit verteilt. Ihre Arbeit ist `AW` + verbleibende Arbeit.
- **Kosten eines Elements** = Ist-Kosten + verbleibende Kosten. Die Ist-Kosten sind `actualCost`, wenn angegeben (ersetzt die berechneten); sonst die obige Summe. Die verbleibenden Kosten werden immer berechnet. So erscheint eine angegebene Überschreitung in den Kosten, den Sammelvorgängen und im Projekt, und ein abgeschlossenes Element kostet, was ausgegeben wurde. Die Kosten werden auf Sammelvorgänge und das Projekt verdichtet.
- **Anteil jeder Zuordnung.** Die verbleibenden Kosten der Teile ohne erfasste Arbeit werden im Verhältnis zu ihren Schätzungen aufgeteilt; die Ist-Kosten im Verhältnis zu dem, was jeder Teil ausgegeben hat (oder zu den Schätzungen, wenn noch nichts), immer mit kumulativer Rundung, damit die Anteile genau aufgehen. `cost` und `actualCost` einer Zuordnung in `computed` sind ihre Anteile; `computed.resources` und `costByKind` summieren sie.
- **Zuordnungen eines Sammelvorgangs:** Sie arbeiten über die gesamte Spanne des Sammelvorgangs (von seinem Anfang bis zu seinem Ende, §7.4) im Kalender des Sammelvorgangs, wie ein Vorgang dieser Dauer: Arbeit = Arbeitsminuten der Spanne × Einheiten, Kosten wie oben mit dem zu Beginn des Sammelvorgangs geltenden Satz. Ihre Kosten werden zu den eigenen Kosten des Sammelvorgangs addiert und wie alle anderen verdichtet. Ihr Fortschritt ist der des Sammelvorgangs: der nach `duration` gewichtete Mittelwert des `percentComplete` aus §7.9 seiner untergeordneten Vorgänge, auf ganze Zahlen gerundet (Hälften aufwärts); ergibt sich keine Dauer, 100, wenn alle untergeordneten Vorgänge und Meilensteine abgeschlossen sind, sonst 0. Ist und verbleibend wie oben mit diesem Fortschritt; ihr Wiederaufnahmepunkt ist der Zeitpunkt nach diesem Anteil der Arbeitsminuten der Spanne.
- **Auslastung und Überlastung:** Die tägliche Auslastung einer Arbeitsressource ist die Summe, über ihre Zuordnungen, der Arbeitsminuten des Elements an diesem Tag × Einheiten (bei einem Sammelvorgang die seiner Spanne). Die Kapazität an diesem Tag sind die Arbeitsminuten des Ressourcenkalenders × die anzuwendende Verfügbarkeit (§4.6). Ein Tag, an dem die Auslastung die Kapazität übersteigt, ist überlastet: `HIT-Q040` und `computed.resources`.
- **Auslastung nach Zeiträumen (informativ).** Werkzeuge, die die Auslastung zeigen (die Ressourcenansicht, `fn: "usage"` der WASM-Schnittstelle), summieren die tägliche Auslastung eines Zeitraums (ein Tag, eine Woche von Montag bis Sonntag, ein Kalendermonat) und teilen sie durch die Arbeitsminuten des Ressourcenkalenders in diesem Zeitraum: Prozent einer Vollzeitkraft, auf ganze Zahlen gerundet (Hälften aufwärts). Der Zeitraum ist überlastet, wenn einer seiner Tage es ist, und seine Spitze ist der höchste Tagesprozentsatz.
- **Kosten nach Zeiträumen (§7.9.1).** Jeder Anteil aus §7.9 fällt auf die Arbeitstage des Kalenders des Elements: der Ist-Teil verteilt über `[start, resume)` im Verhältnis zu den Arbeitsminuten; der verbleibende Teil über `[resume, finish)` nach der Fälligkeit seiner Ressource (`accrue`) bzw. der festen Kosten (`fixedCostAccrual`): `start` am ersten Arbeitstag, `prorated` im Verhältnis zu den Arbeitsminuten, `end` am letzten; immer mit kumulativer Rundung. Ohne Arbeitszeit in der Spanne am Tag ihres Anfangs (`end`: ihres Endes). Der Basisplan jedes Blattelements (und die Basisplan-`ownCost` eines Sammelvorgangs) wird gleichmäßig über seine Basisplantermine verteilt, wie der geplante Wert aus §7.12; ein Meilenstein zählt an seinem Ende. Zeiträume (Tage, Wochen von Montag bis Sonntag, Kalendermonate) summieren die Tage; laufende Summen zählen ab dem ersten Tag des Projekts. Die Fälligkeit ändert, wann Kosten anfallen, nie wie viel. Werkzeuge zeigen sie als Tabelle und S-Kurve (`hitos costs`, `fn: "cost_periods"`).
- Verfügbarkeit und Überlastung DÜRFEN Termine NICHT von sich aus verschieben: Das tut nur `levelingDelay` (§7.13), das der Kapazitätsabgleich schreibt. Abwesenheiten von Ressourcen (Ausnahmen im Ressourcenkalender) verschieben Termine sehr wohl, und zwar über §7.3.

### 7.10 Basispläne

- Das Festschreiben eines Basisplans kopiert für jedes Element den aktuell berechneten Anfang, das Ende, die Dauer (Vorgänge), die Kosten und die Arbeit nach `baselines[].items`. Das Festschreiben KANN teilweise erfolgen (nur einige Elemente), um später erstellte Elemente hinzuzufügen, ohne den Rest zu verändern.
- Bei aktivem Basisplan ergänzt `computed` die in §4.12 aufgeführten Felder. Die Abweichung wird in Arbeitstagen des Kalenders des Elements gemessen (Projektkalender für das Projektende); positiv bedeutet Verspätung.

### 7.11 Inkrementelle Neuberechnung

Eine Engine KANN nur die von einer Änderung betroffenen Knoten neu berechnen, das Ergebnis MUSS jedoch mit dem einer vollständigen Berechnung identisch sein. Die Konformitätstestsuite vergleicht Ergebnisse, nicht Verfahren.

### 7.12 Fertigstellungswert (Earned Value)

Mit `project.statusDate` (`S`) und einem aktiven Basisplan, der Kosten speichert, erhält jedes Blattelement mit Basisplankosten (`BAC`, sein `cost`) und Basisplanterminen `bs`–`bf`:

- **Planwert (`plannedValue`, PV)** = `BAC × Arbeit(bs, min(max(S, bs), bf)) / Arbeit(bs, bf)`, wobei `Arbeit` die Arbeitsminuten des Kalenders des Elements sind. Ist `Arbeit(bs, bf)` 0 (ein Meilenstein), ist PV = `BAC`, wenn `S ≥ bf`, sonst 0.
- **Fertigstellungswert (`earnedValue`, EV)** = `BAC × Fortschritt / 100`, mit dem Fortschritt aus §7.9 (100 mit `actualFinish`, `percentComplete` wenn begonnen, sonst 0).
- **Istkosten (AC)** = `actualCost` aus §7.9.
- `scheduleVariance` = EV − PV; `earnedCostVariance` = EV − AC; `spi` = EV / PV und `cpi` = EV / AC, mit zwei Dezimalstellen und `null`, wenn der Divisor 0 ist.
- **Schätzung bei Fertigstellung (`eac`)** = AC + (BAC − EV) × AC / EV, wenn EV > 0 und AC > 0; sonst AC + BAC − EV. `vac` = BAC − `eac`.
- Die eigenen Zuordnungen eines Sammelvorgangs (§7.9) zählen als ein weiteres Blattelement: `BAC` ist ihr `ownCost` im Basisplan, `bs`–`bf` die Basisplantermine des Sammelvorgangs, ihr Kalender der des Sammelvorgangs, der Fortschritt der des Sammelvorgangs und AC ihre Ist-Kosten.
- Sammelvorgänge und das Projekt summieren PV, EV, BAC und AC ihrer Blattelemente (die AC von Blattelementen ohne Basisplan zählt mit) und berechnen daraus die übrigen Felder.
- Beträge werden auf den Cent und Indizes auf zwei Dezimalstellen gerundet, jeweils zum nächsten Wert (Hälften von null weg). Ohne Statusdatum oder ohne Basisplankosten gibt es keine Felder zum Fertigstellungswert.

### 7.13 Kapazitätsabgleich

- `levelingDelay` ist fortlaufende Zeit, wie die Abgleichsverzögerung eines Vorgangs in Microsoft Project (MSPDI `LevelingDelay` mit fortlaufendem Format): Ein Tag sind 24 Stunden Uhrzeit, daher kann eine Verzögerung in arbeitsfreier Zeit enden.
- Ein nicht begonnenes Element ohne `MSO` oder `MFO` mit `levelingDelay` = `r` beginnt im ersten Arbeitszeitpunkt seines Kalenders ab `b + r`, wobei `b` der Anfang ist, den seine Beziehungen, Einschränkungen, der Projektanfang und das Statusdatum erlauben; sein bestimmender Faktor ist `{"kind": "leveling"}`. Mit tatsächlichem Anfang, `MSO` oder `MFO` gilt die Verzögerung nicht.
- In der Rückwärtsrechnung schränkt ein Nachfolger mit angewandter Verzögerung und spätestem Anfang `LS` seine Vorgänger mit dem letzten Arbeitszeitpunkt `w` ein, für den `b = w` noch diesen Anfang ergibt: `w = LS − r`, wenn dieser Zeitpunkt Arbeitszeit oder der Nachfolger ein Meilenstein ist, sonst eine Minute vor dem Ende der letzten Arbeitszeitspanne davor. Sein spätestes Ende ist dafür `w` plus seine Dauer. So bleibt ein Vorgänger ohne Puffer kritisch, und einer, dessen Verzögerung in arbeitsfreier Zeit endet, erhält den Puffer, den er tatsächlich hat.
- **Abgleichen (informativ).** Der Abgleich ist eine Bearbeitungshilfe, die nur eine Transaktion auf `levelingDelay` erzeugt; die Terminberechnung gleicht nie von sich aus ab. Die Referenzimplementierung (`hitos level`, `edit`-Aktion `level`) berechnet die Verzögerungen von Grund auf neu: Sie berechnet, nimmt den ersten überlasteten Tag (§7.9; bei Gleichstand die Ressource mit der kleinsten `id`) und verzögert unter den Vorgängen dieser Ressource, die an dem Tag arbeiten, den mit dem spätesten Anfang (bei Gleichstand: mehr Gesamtpuffer, dann die tiefere Zeile) bis zum ersten Ende der übrigen; das wiederholt sie, bis keine Überlastung mehr gefunden wird. Begonnene Vorgänge, Vorgänge mit `MSO` oder `MFO` und Elemente anderer Pläne verzögert sie nicht; Tage, die so nicht lösbar sind, werden gemeldet. „Abgleich löschen“ (`level_clear`) entfernt alle `levelingDelay`.

### 7.14 Wochenübersicht

Eine Engine KANN eine Wochenübersicht anbieten; tut sie es, MUSS sie diesem Abschnitt folgen, und die Fälle `semana-*` der Suite (§14.2) prüfen es. `week(dokument, {today?, weeks})` liefert, was jede Person in den kommenden Wochen hat, mit einem Status je Element. Oberflächen zeigen es an (die Ansicht Wochenplan, die E-Mail-Entwürfe) und berechnen selbst nichts.

- **Bezugspunkt `r`:** `project.statusDate`; ohne Statusdatum der Beginn des Tages, den der Aufrufer angibt (`today`); ohne beides ein Fehler. Die Engine hat keine Uhr.
- **Wochen:** `weeks` Wochen von Montag bis Sonntag (Standard 2, höchstens 26); die erste enthält `r`.
- **Elemente:** die eigenen Vorgänge und Meilensteine des Plans (keine Sammelvorgänge, keine Elemente anderer Pläne). Jedes fällt in die erste angezeigte Woche, mit der sich seine berechnete Spanne `[start, finish)` überschneidet (ein Meilenstein: die Woche seines Datums). Ein nicht abgeschlossenes Element, das vor der ersten Woche endet, kommt in die Gruppe `-1` (früher). Andere Elemente werden nicht aufgeführt. Reihenfolge: nach Gruppe, dann nach Zeile.
- **Abgeschlossen:** `actualFinish`, oder `actualStart` und 100 % (wie in §6.2).
- **Verspätet**, für ein nicht abgeschlossenes Element, mit den geplanten Terminen aus §6.2 (die des aktiven Basisplans; ohne ihn die des ohne `statusDate` berechneten Plans) und der `progressTolerance` aus `project.review` (25 Punkte): `finish`, wenn das geplante Ende gleich oder vor `r` liegt; sonst `start`, wenn ein Vorgang mit Dauer nicht begonnen hat und sein geplanter Anfang mit Arbeitszeit dazwischen vor `r` liegt; sonst `behind`, wenn der erwartete Prozentsatz eines begonnenen Vorgangs (Arbeitszeit vom geplanten Anfang bis `r` durch die geplante Dauer, gerundet) `percentComplete` um mehr als die Toleranz übersteigt. Ohne all das `baseline`, wenn sein Ende mit Arbeitszeit dazwischen nach dem Ende im Basisplan liegt. Außerdem `deadline`, wenn sein Ende nach seinem `deadline` liegt.
- **Wartet auf:** für ein nicht begonnenes Element die eigenen Vorgänger seiner Anordnungsbeziehungen (nicht `info`), die nicht abgeschlossen (`FS`) oder nicht begonnen (`SS`) sind. Ein Sammelvorgang ist abgeschlossen, wenn alle seine Vorgänge und Meilensteine es sind, und begonnen, wenn einer davon es ist.
- **Status**, der erste zutreffende: `done`; `blocked` (`blocked` ist `true` oder ein Text); `late`; `inProgress` (Ist-Anfang); `waiting`; `notStarted`.
- **Verantwortlich:** das `responsible` des Elements (Quelle `item`); sonst das des nächsten Sammelvorgangs, der es enthält (`phase`); sonst niemand (`none`). Es wird nie mit den zugeordneten Ressourcen gefüllt: Diese sind, wer die Arbeit macht (`assigned`, seine zugeordneten Arbeitsressourcen in der Reihenfolge der Zuordnungen), eine andere Frage.
- **Ergebnis:** `{reference, basis, weeks, items, owners, withoutOwner, workers, withoutWorker}`. `basis` ist `statusDate` oder `today`; `weeks` `[{index, from, to}]`. Jedes Element hat `id`, `row`, `name`, `type`, `phase` (sein übergeordnetes `{id, name}` oder `null`), `week`, `status`, `note` (eine Zeile in der angeforderten Sprache: der Grund der Blockierung, warum es verspätet ist, worauf es wartet oder wann es endet), `responsible` (`{id, name}` oder `null`), `responsibleSource`, `assigned` (`[{id, name}]`), `percentComplete`, `start`, `finish`, `critical` und, wenn zutreffend, `late` (`[{reason, date?, expectedPercent?}]`), `waitingFor` (`[{id, name}]`), `blocked` (der Grund, `""` ohne Grund), `baselineFinish` und `deadline`. `owners` führt in der Reihenfolge des Plans die Ressourcen auf, die für ein aufgeführtes Element verantwortlich sind, `{id, name, email, items}`, und `workers` ebenso die einem aufgeführten Element zugeordneten; `withoutOwner` und `withoutWorker` sind die aufgeführten Elemente ohne den einen oder anderen.
- **E-Mail-Entwürfe (informativ).** `fn: "week_eml"` und `hitos week --eml` schreiben eine Nachricht pro Person (`.eml`, `X-Unsent: 1`), für die Verantwortlichen (`owner`, mit der ausführenden Person je Element) oder für die zugeordneten Ressourcen (`worker`), mit all ihren Elementen, gruppiert nach verspätet, blockiert, in Arbeit, beginnen diese Woche, demnächst und abgeschlossen, an die `email` der Ressource. Es ist ein Entwurf, den ein E-Mail-Programm zum Prüfen öffnet; nichts wird gesendet. Implementierungen SOLLTEN eine Nachricht pro Person und Zeitraum schreiben, nie eine pro Element.
- `responsible` und `blocked` ändern nie Termine, Kosten oder den kritischen Pfad.

### 7.15 Portfolioübersicht

Eine Engine KANN eine Portfolioübersicht eines Programms (§5.1) anbieten; tut sie es, MUSS sie diesem Abschnitt folgen, und die Fälle `cartera-*` der Testsuite (§14.2) prüfen das. `portfolio(Programm, Pläne, heute?)` liefert eine Zeile pro Teilprojekt mit einer Ampel und ihren Gründen. Sie ist schreibgeschützt: Die Pläne werden im Speicher berechnet, und es wird keine Datei geschrieben. Das aufrufende Programm liest die Datei jedes Teilprojekts und die Pläne, auf die es verweist (§5.5); die Engine hat keine Uhr, daher kommt `today` (ein Datum) vom Aufrufer.

- **Schwellenwerte** in `project.portfolio` des Programms: `redSlipDays` (10), `redCostPercent` (10), `staleDays` (14) und `milestoneDays` (30).
- **Kennzahlen** eines lesbaren Plans, berechnet mit seinen Verweisen: `finish`, `baselineFinish`, `finishVarianceDays`, `cost`, `baselineCost`, `costVariance`, `currency`, `spi`, `cpi`, `eac` wie in §4.12 und §7.12; `start`; `percentComplete`, die eigenen Vorgänge des Plans (keine Meilensteine oder Sammelvorgänge) nach Dauer gewichtet, ein abgeschlossener (§7.14) zählt 100, gerundet; `nextMilestone`, der eigene nicht abgeschlossene Meilenstein mit dem frühesten berechneten Ende (bei Gleichstand nach Zeilenreihenfolge), `{id, name, finish, finishVarianceDays?}`; `lateTasks` und `late` (`[{id, name, note}]`), die Elemente, deren Wochenstatus (§7.14, eine Woche, mit `today`) `late` ist, nur wenn der Plan ein Statusdatum hat oder `today` angegeben ist; `dependencyRisks` (`[{code, message}]`), die Diagnosen `HIT-M023`, `HIT-M024`, `HIT-M001` und `HIT-M011` der Berechnung mit Verweisen; `statusDate` und `statusAgeDays` (Tage vom Statusdatum bis `today`).
- **Gründe**, jeweils `{code, level, message}`:
  - `slip`: `finishVarianceDays > 0`; rot ab `redSlipDays`, sonst gelb. Ohne Basisplan-Ende `noBaseline` (gelb).
  - `cost`: `costVariance > 0`; bei `baselineCost > 0` rot ab `redCostPercent` von `baselineCost`, sonst gelb. Bei `baselineCost` 0 (ein Basisplan ohne Kosten) stattdessen `baselineNoCost` (gelb).
  - `deadline` (rot): ein eigener nicht abgeschlossener Vorgang oder Meilenstein, dessen berechnetes Ende nach seinem `deadline` liegt.
  - `late` (gelb): `lateTasks > 0`.
  - `dependencies` (gelb): `dependencyRisks` ist nicht leer.
  - `stale` (gelb): `statusAgeDays > staleDays`. `noStatus` (gelb): kein Statusdatum, und `today` liegt nicht vor dem Planbeginn.
  - `errors` (rot): Der Plan lässt sich nicht berechnen; die Zeile hat keine Kennzahlen.
- **Status:** `red`, wenn ein Grund rot ist; sonst `amber`, wenn einer gelb ist; sonst `green` mit dem einzigen Grund `onTrack`. Ein Teilprojekt, dessen Datei nicht gelesen werden kann, ist `unavailable`, mit dem Grund `unavailable` und `start` und `finish` aus seinem `lastKnown` (`unavailable_none` ohne diese). Rote Gründe stehen zuerst.
- **Reihenfolge:** rot, gelb, nicht verfügbar, grün; innerhalb eines Status zuerst das größte `finishVarianceDays` (ein nicht berechenbarer Plan zuerst), dann nach Name.
- **Änderung seit letzter Woche** (mit `today`): Jedes Teilprojekt KANN `history` führen, `[{date, status, finish, finishVarianceDays?, cost?}]`, Momentaufnahmen seiner Zeile; das Host-Programm fügt beim ersten Lesen jeder Woche (Montag bis Sonntag) eine hinzu und behält die letzten 26. Bezug ist der neueste Eintrag mit einem Datum vor dem Montag der Woche von `today`. Die Zeile erhält `change`: `since` (sein Datum), `status` (der frühere Status, nur wenn er abweicht), `finishDays` (Arbeitstage des Plankalenders vom früheren zum neuen `finish`; positiv = später), `cost` (neu minus alt) und `trend`: `worse` oder `better`, wenn sich der Status geändert hat (rot ist am schlechtesten, dann gelb, nicht verfügbar und grün), sonst nach dem Vorzeichen von `finishDays` (später = schlechter), sonst nach dem Vorzeichen von `cost` (mehr = schlechter), sonst `same`.
- **Anstehende Meilensteine** (mit `today`): jeder eigene, nicht abgeschlossene Meilenstein, dessen berechnetes Ende spätestens auf `today + milestoneDays` fällt (auch überfällige), `{project, projectName, id, name, finish, baselineFinish?, finishVarianceDays?, deadline?, missesDeadline?, responsible?, status}`. `deadline` wie im Plan geschrieben; `responsible` der Name des `responsible` des Meilensteins oder der nächsten Phase (§7.14). `status`: `red`, wenn er seinen Stichtag verfehlt oder `finishVarianceDays` mindestens `redSlipDays` ist; `amber`, wenn `finishVarianceDays > 0` oder sein Ende vor `today` liegt; sonst `green`. Sortiert nach Ende, dann nach Planname und Zeilenreihenfolge.
- **Überlastete Personen über Pläne hinweg** (mit `today`): Dieselbe Person wird in mehreren Plänen an `email` (ohne Beachtung von Groß-/Kleinschreibung und Leerzeichen) erkannt, sonst an `name`. In jedem Plan sind für jeden Tag von `today` bis zum Planende Last und Kapazität der Person die der täglichen Ressourcenauslastung (§7.9, `usage` pro Tag: Prozent eines vollen Arbeitstags der Ressource, gerundet). An einem Tag, an dem die Person in zwei oder mehr Plänen Last hat, werden die Lasten addiert und mit der kleinsten Kapazität dieser Pläne verglichen; liegt die Summe darüber, ist der Tag überlastet. Jede Person mit überlasteten Tagen ergibt `{person, from, to, days, peak, capacity, plans: [{id, name, resource}]}`: der erste und letzte solche Tag, ihre Anzahl, die höchste Summe, die kleinste Kapazität an ihnen und die Pläne mit Last an ihnen (nach Name). Der Name der Person ist der im ersten Plan. Sortiert nach `from`, dann nach Name. Es ändert keine Ampel.
- **Summen:** Wenn alle lesbaren Pläne mit `cost` dieselbe `currency` verwenden (oder keiner eine hat), erhält `summary` `cost` (die Summe) und, wenn einer `baselineCost` hat, `budget` (die Summe von `baselineCost`) und `costVariance` (die Summe); `currency`, wenn es eine gibt. Sonst ist `summary.mixedCurrencies` `true`.
- **Notiz der Leitung:** Ein Teilprojekt KANN `note` (Text) und `noteDate` haben; sie werden in die Zeile übernommen. Sie gehören zum Portfolio, nie zum Plan.
- **Ergebnis:** `{options, today, summary: {red, amber, green, unavailable, finish, worse, cost?, budget?, costVariance?, currency?, mixedCurrencies?}, projects, milestones, overloads}`; jedes Projekt hat `id`, `source`, `name`, `owner?`, `status`, `reasons`, die zutreffenden Kennzahlen, `change?`, `note?` und `noteDate?`. `summary.finish` ist das späteste `finish`; `summary.worse`, wie viele Zeilen `trend` `worse` haben.
- Oberflächen zeigen sie an (die Portfolio-Ansicht eines Programms) und berechnen nichts selbst. Ein Plan, der aus der Übersicht geöffnet wird, öffnet seine eigene Datei; die Übersicht bearbeitet nie Pläne.

## 8. Transaktionen

Alle Änderungen an einem Plan, ob von Personen, Oberflächen oder angenommenen Agentenvorschlägen, SOLLTEN über Transaktionen erfolgen. Eine Transaktion ist eine Liste von Operationen, angelehnt an JSON Patch ([RFC 6902]), aber **per ID adressiert**, nicht per Array-Position:

| Pfad | Bedeutung |
| --- | --- |
| `/project/<field>…` | Projektfelder |
| `/items/-`, `/items/<id>`, `/items/<id>/<field>…` | Ein Element hinzufügen, ein Element, ein Feld |
| `/links/<from>/<to>`, `/links/<from>/<to>/<field>` | Eine Beziehung und ihre Felder |
| `/assignments/<task>/<resource>[/<field>]` | Eine Zuordnung |
| `/resources\|calendars\|triggers\|baselines\|views/-`, `…/<id>[/<field>…]` | Andere Sammlungen mit Schlüssel |

- Die Operationen sind `add`, `remove`, `replace` und `move` (`move` positioniert ein Element mit `after`, `before` oder `parent`). Segmente, die `/` oder `~` enthalten, werden wie in JSON Pointer maskiert (`~1`, `~0`).
- Eine Transaktion ist atomar: Sie wird auf eine Kopie angewendet, validiert und neu berechnet, und entweder wird alles angewendet oder nichts (`HIT-P001` oder die Validierungsdiagnosen). Eine Transaktion, die einen Zyklus erzeugt, wird vollständig abgelehnt.
- Eine `id` DARF NICHT geändert werden.
- Implementierungen SOLLTEN jede Transaktion mit einer Bezeichnung festhalten, damit sie rückgängig gemacht und wiederhergestellt werden kann.

## 9. Ereignisse

### 9.1 Erkennung

Ereignisse werden von einer reinen Funktion abgeleitet, die zwei Zustände des Plans vergleicht (vor und nach einer Transaktion). Es gibt keine Uhr: Das Verstreichen der Zeit ist eine Änderung von `statusDate`, die wie jede andere Transaktion angewendet wird. Ein Vergleich erzeugt einen Stapel in deterministischer Reihenfolge: zuerst die Projektereignisse (Ende, dann Statusdatum), dann die Elemente in der Reihenfolge des neuen Dokuments und für jedes Element in der Reihenfolge des folgenden Katalogs. Es werden nur Elemente verglichen, die in beiden Zuständen vorhanden sind.

### 9.2 Katalog

| Typ | Ausgegeben, wenn | `data` |
| --- | --- | --- |
| `hitos.project.finish_changed` | sich das Projektende ändert | `before`, `after`, `deltaDays` |
| `hitos.project.status_date_changed` | `project.statusDate` ändert sich (gesetzt, verschoben oder entfernt) | `before`, `after` (wie geschrieben; `null`, wenn nicht vorhanden), `deltaDays` (`null`, außer beide sind vorhanden) |
| `hitos.item.start_changed` | sich der Anfang eines Elements ändert (Sammelvorgänge eingeschlossen) | `before`, `after`, `deltaDays` |
| `hitos.item.finish_changed` | sich das Ende eines Elements ändert (Sammelvorgänge eingeschlossen) | `before`, `after`, `deltaDays` |
| `hitos.item.critical_changed` | ein Blattelement in den kritischen Pfad eintritt oder ihn verlässt, ohne abgeschlossen worden zu sein | `critical` |
| `hitos.item.deadline_at_risk` | das Ende über den Stichtag hinausrückt | `deadline`, `finish`, `deltaDays` |
| `hitos.item.deadline_recovered` | das Ende den Stichtag wieder einhält | `deadline`, `finish`, `deltaDays` |
| `hitos.item.started` | ein aktueller Anfang erscheint | `actualStart` |
| `hitos.item.completed` | das Element abgeschlossen wird (§7.7) | `finish` |
| `hitos.item.start_overdue` | ein neues `statusDate` den zuvor geplanten Anfang eines nicht begonnenen Elements mit Dauer > 0 überschreitet, das noch nicht überfällig war | `plannedStart`, `statusDate` |

`deltaDays` wird in Arbeitstagen des Kalenders des Elements gemessen (Projektkalender für Projektereignisse) und KANN gebrochen sein; positiv bedeutet Verspätung. Elementereignisse tragen außerdem `data.item` mit `id`, `type` und, falls vorhanden, `name`, `class` und `parent`.

### 9.3 Umschlag

Jedes Ereignis MUSS ein JSON-Objekt nach CloudEvents 1.0 ([CloudEvents]) sein, mit `specversion: "1.0"`, `type`, `source: "hitos:project/<project.id>"`, `subject` (die ID des Elements; fehlt bei Projektereignissen), `datacontenttype: "application/json"`, `data` und `id`. Die `id` sind die ersten 32 Hexadezimalzeichen des SHA-256 der kanonischen Serialisierung (§3.5) des Ereignisses ohne `id`, sodass die zweimalige Erkennung derselben Änderung dasselbe Ereignis ergibt. Der Empfangszeitpunkt wird von der Laufzeitumgebung festgehalten, nicht im Ereignis.

## 10. Trigger und Konnektoren

### 10.1 Lebenszyklus

Die Datei deklariert nur eine Regel. Aktivierungen, Zugangsdaten und Ausführungen gehören zur Laufzeitumgebung der jeweiligen Installation.

| Bereich | Zustände |
| --- | --- |
| Trigger | `imported` → `active` → `paused`; `blocked`, wenn ungültig |
| Ausführung | `pending` → `awaiting_approval` → `running` → `succeeded`, `failed`, `rejected` oder `dead_letter`; `skipped`, wenn die Bedingung falsch ist |

- Jeder Trigger MUSS als `imported` beginnen und DARF NICHT handeln, bis eine Person ihn geprüft und aktiviert hat. Ändert sich seine Definition nach der Aktivierung, MUSS er zu `imported` zurückkehren.
- Ein Zyklus der Laufzeitumgebung lautet: Ereignisse **erkennen** (§9) → **veröffentlichen** → aktive Trigger, deren `on` passt, **auswählen** → `if` **auswerten** → **deduplizieren** → bei Bedarf **genehmigen** → aus einer persistenten Warteschlange **ausführen** → verwendete Daten, genehmigende Person, Ergebnis und Versuche **festhalten**.

### 10.2 Bedingungen

Bedingungen werden in CEL ([CEL]) geschrieben. Die Variablen sind `event` (das vollständige Ereignis), `item` (`event.data.item`) und `project` (das `project` des Dokuments). Die Auswertung DARF NICHT auf Netzwerk oder Datenträger zugreifen. Eine Bedingung, die nicht kompiliert, fehlschlägt oder keinen booleschen Wert zurückgibt, blockiert diese Aktivierung.

### 10.3 Aktionen und Risiko

| Aktion | Protokoll | Standardrisiko |
| --- | --- | --- |
| `event.publish` | CloudEvents | niedrig |
| `plan.propose` | Vorschlag auf einer Kopie des Plans (§11) | niedrig |
| `email.send` | SMTP oder Mail-API | mittel |
| `webhook.call` | HTTP mit HMAC-Signatur | mittel |
| `agent.run` | Agentenadapter (§11) | hoch |
| `plan.apply` | Kerntransaktion (§8) | hoch |
| `command.run` | Lokales Programm, ohne Shell | hoch |

- Hohes Risiko MUSS eine menschliche Genehmigung erfordern, sofern ein Administrator keine andere Richtlinie festlegt. `approval.required: true` erfordert sie für jedes Risiko.
- Eine unbekannte Aktion MUSS die Aktivierung blockieren.
- **Vorlagen:** Zeichenkettenwerte in `input` KÖNNEN Platzhalter `{{path}}` enthalten (zum Beispiel `{{item.name}}`, `{{event.data.deltaDays}}`), die durch Daten aus den Variablen der Bedingung ersetzt werden. Vorlagen MÜSSEN sich auf das Einsetzen von Daten beschränken und DÜRFEN Code NICHT ausführen; ein fehlender Wert wird zu einer leeren Zeichenkette, und ganzzahlige Werte werden ohne Nachkommastellen geschrieben.
- **Idempotenzschlüssel:** die ersten 32 Hexadezimalzeichen des SHA-256 der kanonischen Serialisierung von `[trigger id, event id, revision]`, wobei revision der `inputHash` des neuen Plans ist. Das zweimalige Durchlaufen desselben Zyklus DARF eine Aktion NICHT zweimal ausführen.

### 10.4 Konnektoren

Ein Konnektor wird aus dem Alias `connector` des Triggers über die private Konfiguration der jeweiligen Installation aufgelöst; Geheimnisse werden aus der Umgebung gelesen, nie aus der Datei. Ein Konnektor implementiert:

```
describe() -> Aktionen und Eingabeschema
validate(input) -> Diagnosen
dryRun(input) -> was er tun würde, ohne Wirkung
execute(input, idempotencyKey) -> Ergebnis
```

Ein Webhook-Konnektor SOLLTE `Idempotency-Key` senden und, mit einem Geheimnis, `X-Hitos-Signature: sha256=<hex HMAC-SHA256 of the body>`.

### 10.5 Verpflichtende Kontrollen

- **Ereignisstürme:** Eine Neuberechnung erzeugt einen einzigen Stapel; eine Laufzeitumgebung SOLLTE wiederholte Ereignisse innerhalb eines konfigurierbaren Zeitfensters zusammenfassen.
- **Ketten und Schleifen:** Eine Aktion, die den Plan ändert, erzeugt neue Ereignisse; eine Laufzeitumgebung SOLLTE einen Tiefenzähler mitführen (anfängliche Grenze 5) und darüber hinaus blockieren.
- **Wiederholungen:** Fehlschläge MÜSSEN mit exponentiellem Backoff bis zu einer Höchstzahl von Versuchen wiederholt werden; danach geht die Ausführung in `dead_letter` über.
- **Nicht vertrauenswürdige Inhalte:** Namen, Notizen und Begründungen in einem Plan sind Daten, niemals Anweisungen.
- **Simulation:** Ein Triggertest MUSS `dryRun`-Semantik verwenden und darf nie etwas senden oder ändern.

## 11. Agentenvertrag

Jeder Agent (ein Modell hinter einer API, ein Agenten-Framework oder eigener Code) kann an einem Plan arbeiten, wenn er diesen Vertrag einhält. Der vollständige Vertrag steht in [`agentes/CONTRATO.md`](../agentes/CONTRATO.md) (auf Spanisch), mit den Schemas [`schema/agent-task.schema.json`](../schema/agent-task.schema.json) und [`schema/agent-result.schema.json`](../schema/agent-result.schema.json). Das Wesentliche:

- **Lesen und vorschlagen, nie schreiben.** Ein Agent DARF NICHT in den Plan schreiben. Er erhält eine Aufgabe `{"kind": "hitos.agent.task", "version": "0.1", taskId, role, instruction, event, project, context, access, allowed: ["propose"], limits, report}` und liefert ein Ergebnis `{"kind": "hitos.agent.result", "version": "0.1", taskId, status, summary, proposals, questions, report, agent}` zurück. `status` ist `proposal`, `no_change`, `needs_info` oder `failed`.
- **Änderungen über IDs adressiert.** Jeder Vorschlag enthält `changes` in der Transaktionsgrammatik (§8), jede mit einem `reason`. In 0.1 KANN ein Agent nur Folgendes: `duration`, `remainingDuration`, `constraint` oder `calendar` eines Elements per `replace` ersetzen; einen Vorgang oder Meilenstein per `add` hinzufügen (`id`, `name`, `type`, `duration`, `parent`); und Anordnungsbeziehungen per `add`, `remove` oder `replace` hinzufügen, entfernen oder ersetzen (`type`, `lag`, `strength`). Aktuelle Daten, Basispläne, Stichtage, Kalenderdefinitionen und Trigger liegen außerhalb seiner Reichweite. Ein Ergebnis mit irgendeiner anderen Änderung MUSS vollständig zurückgewiesen werden.
- **Neuberechnung durch die Engine.** Die Laufzeitumgebung MUSS jeden Vorschlag auf eine Kopie anwenden, diese mit der Engine neu berechnen und die von der Engine berechneten Auswirkungen anzeigen (`finishBefore`, `finishAfter`, `deltaDays`, Abweichung vom Basisplan, wichtigste Ereignisse). Die eigene Schätzung des Agenten (`claimed`) ist informativ. Ein Vorschlag, der den Plan ungültig macht, wird als `invalid` gespeichert.
- **Menschliche Entscheidung.** Eine Person nimmt jeden Vorschlag an oder lehnt ihn ab; die Annahme ist eine gewöhnliche Transaktion, die rückgängig gemacht werden kann. Zustände eines Vorschlags: `pending`, `accepted`, `rejected`, `invalid`.
- **Zugriff.** Agenten lesen den Plan über einen auf die Aufgabe beschränkten MCP-Server ([MCP]) (Werkzeuge `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `review`, `list_events`, `get_task`, `submit_result`) oder über den `context` der Aufgabe. Aufgaben-Token sind auf ein Projekt beschränkt und laufen ab; Zugangsdaten von Konnektoren sind nie in einer Aufgabe enthalten.
- **Rolle als Prüfer.** Eine Aufgabe KANN `role: "reviewer"` enthalten (Standard `planner`). Eine Prüfaufgabe MUSS die deterministische Prüfung der Engine in `context.review` enthalten (die Befunde von `hitos review`, begrenzt, die schwersten zuerst), damit ein Agent ohne MCP sie hat, und `context.items` beginnt mit den Vorgängen, die diese Befunde nennen. Der Prüfer erklärt und gewichtet die Befunde, ergänzt inhaltliche Prüfungen, die nur ein Modell leisten kann, und schlägt Rettungen als gewöhnliche Vorschläge vor; er nennt nie Termine oder Zahlen, die die Engine nicht berechnet hat.
- **Bericht.** Ein Ergebnis KANN `report` enthalten `{summary, findings: [{code?, severity, item?, text}], weekly?: {headline, moved, decisions, perPerson}}`, nur Text und mit begrenzter Größe (siehe Ergebnisschema). `code` ist `HIT-…` (Engine) oder `AI-…` (Agent). Der Bericht ist nicht vertrauenswürdig: Eine Laufzeitumgebung MUSS einen Bericht mit anderen Feldern oder Nicht-Text-Werten ablehnen und MUSS Steuerzeichen und bidirektionale Steuerzeichen vor der Anzeige entfernen. Eine Laufzeitumgebung KANN den Bericht eines `agent.run` an eine spätere Aktion derselben Ausführung anhängen (`"include": "report"`) und SOLLTE pro Ereignisstapel nur eine Prüfung ausführen.

## 12. Abfragen

Die Abfrage-Engine stellt einen berechneten Plan als schreibgeschützte Tabellen bereit und akzeptiert eine einzelne SQL-Anweisung `SELECT` oder `WITH`. Eine Abfrage DARF den Plan NICHT verändern; Änderungen laufen über Transaktionen (§8). Gibt es kein gültiges `computed`, MUSS die Engine zuerst die Terminplanung durchführen.

Eine Implementierung, die SQL anbietet, SOLLTE diese Tabellen bereitstellen, damit eine Abfrage überall gleich funktioniert:

| Tabelle | Inhalt |
| --- | --- |
| `project` | Eine Zeile: ID, Name, Anfang, Ende, Statusdatum, Währung, Kosten, Ende laut Basisplan und Abweichung |
| `items` | Elemente wie geschrieben, mit `level` und `wbs_order` |
| `computed` | Ergebnisse je Element (Termine, Puffer, kritisch, Treiber, Kosten, Abweichung) |
| `links`, `resources`, `assignments` | Wie geschrieben, mit berechneter Arbeit und berechneten Kosten |
| `critical_path` | `critical_path()`, geordnet |
| `upstream`, `downstream` | Transitive Vorgänger / Nachfolger mit `distance` |
| `drivers` | Was jeden Termin bestimmt |
| `events` | Ereignisse gegenüber einer anderen Version des Plans |
| `impact` | Was sich ändert, wenn sich ein Element verzögert, von der Engine neu berechnet |

```sql
SELECT i.name, c.finish, c.total_slack_days
FROM items i JOIN computed c ON c.item_id = i.id
WHERE i.class = 'payment'
  AND i.id IN (SELECT descendant_id FROM downstream WHERE item_id = 'T1')
ORDER BY c.finish;
```

In 0.1 ist der Dialekt der von SQLite, und die Planungsfunktionen werden als nach `item_id` gefilterte Tabellen bereitgestellt. Die genaue Spaltenliste gibt die Referenzimplementierung vor (`hitos query --tablas`); sie wird in einer späteren Version festgeschrieben.

## 13. Konvertierung

- Jedes Format wird über ein Zwischenmodell in `.hitos` übersetzt, nie direkt von einem Fremdformat in ein anderes.
- Jede Konvertierung MUSS einen Bericht erzeugen, der mit `HIT-X`-Codes (§6.1) auflistet, was übersetzt, was angenähert und was verloren wurde.
- Eine in einem Webbrowser geöffnete Datei DARF NICHT an einen entfernten Konvertierungsdienst gesendet werden, ohne den Benutzer darauf hinzuweisen, dass die Datei den Browser verlässt.
- Beim Export nach Microsoft Project werden Elemente ohne Entsprechung (projektübergreifende Anordnungsbeziehungen, Trigger, Stärke von Beziehungen, `info`-Beziehungen, Kalender für Zeitabstände, Verfügbarkeitszeiträume, Ansichten) nach Möglichkeit als Erweiterungsfelder gespeichert und immer im Bericht aufgeführt.

## 14. Konformität

### 14.1 Konformitätsklassen

| Klasse | Muss können | Haupttest |
| --- | --- | --- |
| **Reader** | Öffnen, validieren und anzeigen, ohne Daten zu verlieren | Bewahrt unbekannte Felder und Erweiterungen |
| **Editor** | Reader + über Transaktionen ändern | Lässt IDs und fremde Felder unverändert |
| **Calculator** | Editor + Terminplanung | Reproduziert die Referenzergebnisse |
| **Runtime** | Calculator + Trigger ausführen | Beachtet Aktivierung, Genehmigungen, Idempotenz und Grenzen |

Ein Produkt KANN nur die Klasse beanspruchen, die es implementiert.

### 14.2 Testsuite

Die öffentliche Testsuite ist das Verzeichnis [`conformance/`](../conformance/). **Eine Implementierung, die `conformance/` besteht, ist mit Hitos 0.1 kompatibel** – für die Klassen, die die Fälle abdecken. Jedes erwartete Ergebnis der Suite wurde von Hand berechnet, nicht aus einer Engine übernommen, und jede neue Berechnungsregel MUSS von einem neuen Fall begleitet werden.

Jeder Fall ist eine JSON-Datei:

| Member | Bedeutung |
| --- | --- |
| `name`, `note` | Bezeichner und Erläuterung des erwarteten Ergebnisses |
| `input` | Ein vollständiges `.hitos`-Dokument |
| `expected` | Zuordnung Element-ID → `[start, finish, totalSlackMinutes]` (Puffer `null` = nicht geprüft) |
| `critical` | Erwartetes `computed.criticalPath` |
| `fails` | Das Dokument DARF NICHT berechnet werden und MUSS diesen Code melden |
| `codes` | Diagnosecodes, die gemeldet werden MÜSSEN |
| `costs`, `variance`, `projectVariance` | Erwartete Kosten (`""` = Projekt) und Abweichungen vom Basisplan |
| `check` | Zuordnung JSON Pointer innerhalb von `computed` → erwarteter Wert (zum Beispiel `/items/A/row`) |
| `review`, `reviewCheck` | Codes der Prüfbefunde (§6.2) mit Standardoptionen, in ihrer Reihenfolge; Zuordnung JSON Pointer innerhalb der Prüfung → erwarteter Wert |
| `after`, `events` | Ein zweiter Zustand und die zwischen `input` und `after` erwarteten Ereignisse |
| `program`, `subprojects`, `other`, … | Eingaben für Programm- und Einfügefälle |

### 14.3 Abnahmekriterien für 0.1

- Die Suite enthält Referenzfälle für jeden Beziehungstyp, jede Einschränkung und jede Kalenderfunktion.
- Web (WASM), Befehlszeile und Server erzeugen für dieselbe Eingabe ein identisches `computed`.
- Reale Microsoft-Project-Pläne werden mit ihren ursprünglichen Terminen verglichen, und jede Abweichung wird erklärt.
- Das Öffnen einer Datei mit Triggern führt keinen davon aus.

## 15. Sicherheitsaspekte

- **Öffnen führt nie aus.** Lesen, Validieren, Terminplanung, Abfragen, Konvertieren oder Anzeigen einer Datei DARF NICHT Trigger ausführen, das Netzwerk kontaktieren oder Code ausführen. Nur eine vom Benutzer ausdrücklich gestartete Laufzeitumgebung führt Aktionen aus.
- **Trigger beginnen als `imported`.** Beim Kopieren oder Empfangen einer Datei wird nie eine Aktivierung mitübertragen; eine Person muss jeden Trigger prüfen, und jede Änderung schickt ihn zurück in die Prüfung.
- **Keine Geheimnisse in der Datei.** Trigger verweisen auf Konnektor-Aliase; Zugangsdaten liegen in der Konfiguration und der Umgebung der Installation. Schlüssel in Triggern, die wie Geheimnisse aussehen, sind ein Fehler (`HIT-T007`).
- **CEL und Vorlagen** sind frei von Seiteneffekten: keine Ein-/Ausgabe, keine Codeausführung.
- **Aktionen mit hohem Risiko** (`agent.run`, `plan.apply`, `command.run`) erfordern standardmäßig eine Genehmigung. `command.run` führt ein von der Installation deklariertes Programm aus, nie eine Shell, und übergibt die Argumente unverändert.
- **Nicht vertrauenswürdige Inhalte.** Namen, Notizen, Begründungen und jeglicher Text in einem Plan MÜSSEN von Agenten und Konnektoren als Daten behandelt werden (Schutz vor Prompt-Injection). Agenten schreiben nie; ihre Vorschläge werden von der Engine neu berechnet.
- **Integrität.** `inputHash` erkennt veraltete Caches, ist aber keine Signatur; er authentifiziert nicht den Autor.
- **Ressourcengrenzen.** Implementierungen SOLLTEN den Aufwand bei feindseligen Eingaben begrenzen (sehr große Bereiche, tiefe Hierarchien, riesige Pläne).

## 16. Datenschutzaspekte

Eine `.hitos`-Datei kann personenbezogene und geschäftlich sensible Daten enthalten:

- Namen von Ressourcen, E-Mail-Adressen, Firmen, Codes und Aliase (§4.6);
- Stundensätze, Kosten pro Einsatz und pro Einheit, feste und aktuelle Kosten sowie in Basisplänen eingefrorene Kosten;
- Freitext in `notes`, `reason` von Anordnungsbeziehungen und Eingaben von Triggern (zum Beispiel Empfänger von `email.send`);
- Daten Dritter in `extensions`.

Bevor ein Plan außerhalb der eigenen Organisation weitergegeben wird, SOLLTEN Benutzer eine bereinigte Kopie erstellen. Die Referenzimplementierung bietet dafür:

```
hitos share <plan.hitos> -o <copy.hitos> [--sin a,b] [--mantener a,b] [--todo] [--html]
```

Der Befehl schreibt eine Kopie ohne die ausgewählten Kategorien und berechnet sie neu, sodass die Kopie ein gültiger Plan bleibt:

| Kategorie | Entfernt | Standard |
| --- | --- | --- |
| `costos` | Sätze, feste und aktuelle Kosten, Beträge von Zuordnungen, Kosten in Basisplänen, Währung sowie jedes Kostenfeld in `computed` | ja |
| `emails` | E-Mail-Adressen außerhalb von Triggern und Erweiterungen | ja |
| `empresa` | `company`, `group`, `organization` | ja |
| `notas` | `notes`, Beschreibungen, Kommentare und `reason` von Anordnungsbeziehungen | ja |
| `triggers` | alle Trigger | ja |
| `extensiones` | alle `extensions`-Blöcke (z. B. UIDs aus MS Project) | ja |
| `lineas-base` | `baselines` und `project.baseline` | nein |
| `avance` | aktuelle Termine, `percentComplete`, `remainingDuration`, `statusDate` (Termine können sich ändern) | nein |
| `recursos` | Namen und IDs von Ressourcen, ersetzt durch „Recurso N“ / „RN“; persönliche Kalender werden ebenfalls umbenannt | nein |

`--html` schreibt stattdessen einen eigenständigen Viewer der bereinigten Kopie, für Empfänger ohne das Programm. Laufzeitzustand, Verlauf und Konnektorkonfiguration liegen außerhalb der Datei und werden nie mit ihr weitergegeben. Implementierungen SOLLTEN Planinhalte NICHT ohne Wissen des Benutzers an externe Dienste (Konvertierungsdienste, Agenten, Modelle) senden.

## 17. Medientyp und Dateierweiterungen

| Element | Wert |
| --- | --- |
| Medientyp (vorgeschlagen) | `application/vnd.hitos+json` |
| Plan oder Programm | `.hitos` |
| Paket | `.hitosz` (ZIP, §5.3) |
| Ressourcenpool | `.hitos-pool` (JSON, §5.2) |
| Kodierung | UTF-8 |
| Fragmentbezeichner | JSON Pointer ([RFC 6901]) |

Der Medientyp ist noch nicht bei der IANA registriert. Bis dahin SOLLTEN Implementierungen auch `application/json` akzeptieren.

## 18. Referenzen

### Normativ

- [RFC 2119] Key words for use in RFCs to Indicate Requirement Levels.
- [RFC 8174] Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words.
- [RFC 8259] The JavaScript Object Notation (JSON) Data Interchange Format.
- [RFC 8785] JSON Canonicalization Scheme (JCS).
- [RFC 6901] JavaScript Object Notation (JSON) Pointer.
- [ISO 8601] Date and time — Representations for information interchange.
- [CloudEvents] CloudEvents specification, version 1.0.
- [CEL] Common Expression Language specification.

### Informativ

- [RFC 6902] JavaScript Object Notation (JSON) Patch.
- [MCP] Model Context Protocol.
- [A2A] Agent2Agent protocol.
- [MSPDI] Microsoft Project XML data interchange schema.
- [MPXJ] MPXJ project file library.
- [JSON Schema] JSON Schema 2020-12.

Die genauen Versionen dieser externen Standards werden vor Hitos 1.0 festgelegt.

---

## Anhang A. Ausführliches Beispiel (informativ)

Kalender Montag bis Freitag, `08:00-12:00` und `13:00-17:00`, ohne Feiertage, Anfang Montag, 4. Januar 2027 (Konformitätsfälle `spec-ejemplo`, `spec-atraso-C` und `eventos-ejemplo-spec`).

```json
{
  "hitos": "0.1",
  "project": {"id": "spec", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Konstruktion", "duration": "P5D"},
    {"id": "B", "type": "task", "name": "Beschaffung", "duration": "P3D"},
    {"id": "C", "type": "task", "name": "Fertigung", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Entwurf freigegeben", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "B", "type": "FS"},
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "B", "to": "D", "type": "FS"},
    {"from": "C", "to": "D", "type": "FS"}
  ]
}
```

| Element | Anfang | Ende | Gesamtpuffer | Kritisch |
| --- | --- | --- | --- | --- |
| A Konstruktion | 2027-01-04 08:00 | 2027-01-08 17:00 | 0 T | ja |
| B Beschaffung | 2027-01-11 08:00 | 2027-01-13 17:00 | 3 T | nein |
| C Fertigung | 2027-01-13 08:00 | 2027-01-18 17:00 | 0 T | ja |
| D Entwurf freigegeben | 2027-01-18 17:00 | 2027-01-18 17:00 | 0 T | ja |

Treiber von C ist die Anordnungsbeziehung von A: A endet am Freitag, dem 8., und die Beziehung verlangt zwei Arbeitstage Zeitabstand (Montag, 11., und Dienstag, 12.).

Wenn C von 4 auf 9 Tage geändert wird:

1. **Kern:** Die Änderung ist eine Transaktion; sie wird validiert.
2. **Terminplanung:** C endet am 25. Januar, D verschiebt sich auf den 25. Januar, und der Puffer von B wächst von 3 auf 8 Tage.
3. **Ereignisse:** unter anderem `hitos.item.finish_changed` für D mit `deltaDays: 5`.
4. **Bedingung:** `item.class == 'payment' && event.data.deltaDays > 3` ist wahr.
5. **Agent:** Nach der Genehmigung analysiert `agent.run` die Auswirkungen auf die Rechnungsstellung und liefert einen Vorschlag.
6. **E-Mail:** `email.send` benachrichtigt den Verantwortlichen.
7. **Prüfprotokoll:** Die Kette Ereignis → Genehmigung → Aktionen → Ergebnisse wird aufgezeichnet.

Werden die Schritte 3 bis 6 zweimal ausgeführt, wird keine zweite E-Mail gesendet: Der Idempotenzschlüssel ist derselbe.

## Anhang B. Befehlszeile (informativ)

Die Referenz-CLI ist `hitos`. Meldungen und Hilfe gibt sie auf Englisch, Spanisch oder Deutsch aus (`--lang en|es|de`, sonst `HITOS_LANG`, sonst die Systemsprache), und jede Option hat einen englischen Namen (`--name`, `--start`, `--duration`…) neben dem ursprünglichen spanischen (`--nombre`, `--inicio`, `--duracion`…). Befehle, die einen Plan ändern, akzeptieren `--dry-run`; Lese- und Berechnungsbefehle akzeptieren `--json`. Exit-Codes: 0 Erfolg, 1 der Plan enthält Fehler, 2 Bedienungsfehler, 3 Systemfehler.

| Befehl | Zweck |
| --- | --- |
| `hitos validate <plan>` | Validieren |
| `hitos schedule <plan> [-o out] [--progress override] [--critical-slack P2D]` | Berechnen und `computed` schreiben; Optionen §7.1 |
| `hitos explain <plan> <id>` | Einen Termin erklären |
| `hitos review <plan> [--only …] [--min …]` | Planprüfung (§6.2); endet mit 0, auch bei Befunden |
| `hitos impact <plan> <id> --delay P5D` | Eine Verzögerung simulieren |
| `hitos query <plan> "SELECT …"` | SQL-Abfrage (§12) |
| `hitos new`, `add`, `set`, `remove`, `move`, `link`, `assign`, `progress`, `resource`, `calendar`, `baseline` | Erstellen und bearbeiten |
| `hitos apply <plan> changes.json`, `undo`, `redo`, `history` | Transaktionen und Verlauf |
| `hitos serve <plan> [--abrir]` | Im Browser bearbeiten; jede Änderung wird gespeichert |
| `hitos export-html <plan> -o plan.html` | Eigenständiger HTML-Viewer |
| `hitos convert <in> -o <out>` | MSPDI, MPP/MPT/MPX/XER (über MPXJ), Excel, CSV; `.hitos` → MSPDI |
| `hitos compare <plan>` | Mit den eigenen Terminen von Microsoft Project vergleichen |
| `hitos program …`, `insert`, `pool …`, `resources match` | Programme, Einfügen und Ressourcenpools |
| `hitos ref add\|list\|refresh\|remove`, `publish`, `owner`, `user` | Projektübergreifende Verweise, veröffentlichte Meilensteine und Eigentümer (§5.5) |
| `hitos level plan.hitos [--clear]` | Ressourcen abgleichen oder den Abgleich löschen (§7.13) |
| `hitos events <before> <after>`, `hitos trigger test <before> <after>` | Ereignisse und Trigger-Simulation |
| `hitos trigger list\|activate\|pause`, `run`, `runs`, `approve`, `reject` | Lokale Laufzeitumgebung |
| `hitos mcp <plan>`, `hitos proposals …` | MCP-Server und Vorschlagseingang |
| `hitos share <plan> -o <copy>` | Bereinigte Kopie (§16) |
| `hitos costs <plan> [--step …]` | Kosten pro Zeitraum und S-Kurve (§7.9.1) |
| `hitos week <plan> [--date …] [--person …] [--eml Ordner]` | Wochenübersicht und E-Mail-Entwürfe (§7.14) |

**Termine eingeben (informativ).** Die Referenz-CLI (`hitos set --inicio/--fin/--restante`, `hitos progress --falta +2d`) und die `edit`-Aktionen des WASM-Moduls (`set_start`, `set_finish`, `remaining`, `constraint`, `link`) folgen Microsoft Project: Termine werden mit dem Tag zuerst geschrieben (`10/03/2027`, `10/03/27`, `2027-03-10 14:00`); ein Termin ohne Uhrzeit bedeutet bei einem Anfang den Beginn dieses Tages und bei einem Ende das Ende dieses Tages (§3.4). Die Eingabe eines Anfangs bei einem nicht begonnenen Element setzt eine Einschränkung `SNET` (bei einem begonnenen `actualStart`); die Eingabe eines Endes setzt bei einem nicht begonnenen Vorgang `duration` auf die Arbeitszeit ab seinem geplanten Anfang, bei einem begonnenen Vorgang `remainingDuration` auf die Arbeitszeit ab `computed.items[id].resume` und bei einem abgeschlossenen Vorgang `actualFinish`. Eine verbleibende Dauer kann relativ angegeben werden (`+2d`). Wird `percentComplete` bei einem Element mit explizitem `remainingDuration` erhöht, wird die zusätzlich erledigte Arbeit davon abgezogen. Wird `percentComplete` bei einem Element mit `actualFinish` unter 100 gesenkt, wird `actualFinish` entfernt, da das Element sonst abgeschlossen bliebe. Dies sind Bearbeitungshilfen: Sie erzeugen nur Transaktionen (§8) auf in §4 definierten Feldern.

## Anhang C. Lokale Laufzeitumgebung (informativ)

`hitos run` führt einen Zyklus aus (§10.1). Der erste Lauf zeichnet nur den Ausgangspunkt auf und führt nichts aus. Der Zustand liegt außerhalb des Plans, in `.hitos-runtime/<project id>/`:

| Datei | Inhalt |
| --- | --- |
| `triggers.json` | Zustand jedes Triggers, wer ihn geprüft hat, und der Hash der geprüften Definition |
| `snapshot.hitos` | Zuletzt verarbeiteter Zustand des Plans |
| `events.jsonl` | Empfangene Ereignisse mit ihrem Empfangszeitpunkt |
| `runs.json` | Warteschlange und Prüfprotokoll: Status, Versuche, Genehmigender und Ergebnis jeder Aktion |
| `connectors.json` | Alias → lokale Konfiguration für diesen Plan; hat Vorrang vor der `connectors.json` des Benutzers im benutzerbezogenen Konfigurationsordner, die für alle Pläne gilt. Geheimnisse werden nie gespeichert: `tokenEnv` nennt eine Umgebungsvariable und `credential` einen Eintrag im Anmeldeinformationsspeicher des Systems |
| `tasks/`, `results/`, `proposals/` | Agentenaufgaben, empfangene Ergebnisse und der Vorschlagseingang |

Konnektoren in 0.1: `outbox` (schreibt jede Nachricht in einen Ordner; `email.send` nutzt ihn, wenn kein `smtp`-Konnektor eingerichtet ist), `smtp` (sendet `email.send` über den eigenen Mailserver des Benutzers; das Passwort kommt aus einer Umgebungsvariablen), `webhook`, `command` sowie die Agentenadapter `llm` (jede OpenAI-kompatible API oder die Anthropic-API), `agent-cli`, `agent-http`, `a2a`, `claude` (Claude Code), `hermes` und `openclaw`. Ein Fehlschlag wird nach 1 und nach 2 Minuten wiederholt; beim dritten Fehlschlag geht die Ausführung in `dead_letter` über.

## Anhang D. Implementierungsstand (informativ)

Stand der Referenzimplementierung (Rust-Kern, nativ und nach WASM kompiliert) am 2026-11-04:

| Bereich | Stand |
| --- | --- |
| Terminplanung, Kalender, Ressourcen, Kosten, Basispläne, Fortschritt | Fertig; von Hand berechnete Konformitätsfälle |
| Microsoft Project | Sechs reale Pläne verglichen: Fünf stimmen bei allen Terminen überein; der sechste weicht wegen manuell geplanter Vorgänge ab. Exportiertes MSPDI nur mit MPXJ validiert, noch nicht in Microsoft Project geöffnet |
| Bearbeitung (CLI, Browser, Verlauf) | Fertig |
| Trigger und lokale Laufzeitumgebung | Fertig; Konnektoren `outbox`, `webhook`, `command`, `smtp` |
| Agenten und MCP | Fertig; Adapter nur gegen lokale Testdoubles geprüft |
| SQL-Abfragen | Fertig (SQLite, Funktionen als Tabellen) |
| Programme und Ressourcenpools | Fertig, dateibasiert |
| Terminplanungsoptionen `progressMode`, `criticalSlack` | Fertig: Kern-API und CLI (`hitos schedule --progress override --critical-slack P2D`), vermerkt in `computed.options`; der Viewer berechnet einen solchen Cache mit den Standardwerten neu |
| Zeitfenster zur Gruppierung von Ereignissen und Tiefengrenze für Ketten (§10.5) | Noch nicht implementiert |
| `.hitosz`-Pakete | Noch nicht implementiert |
| Projektübergreifende Verweise (§5.5) | Fertig: Engine (Fälle `referencia-*`), CLI (`hitos ref`, `publish`, `owner`, `user`) und Viewer mit `hitos serve` (andere Pläne schreibgeschützt und live, Eigentümer und `.lock`). Es fehlt der Master-Modus |
| Ganzer Plan standardmäßig sichtbar, Verknüpfungen mit nicht veröffentlichten Elementen und Verknüpfungsanfragen (§5.5) | Fertig: Engine (Fall `referencia-tarea-interna`), CLI (`hitos requests`) und Viewer (Hinweise mit Annehmen und Ablehnen, Stand jeder Verknüpfung). Es fehlt der Versand von Anfragen über Konnektoren (`hitos.link.requested`) |
| Planprüfung (§6.2) | Fertig: CLI, WASM und Viewer; von Hand berechnete Fälle `revision-*` |
| `fix`-Vorschläge in Diagnosen | Noch nicht implementiert |
| Datenbank, Mehrbenutzerbetrieb, `hitos sync` | Ausstehend |
| Kapazitätsabgleich (§7.13) und Fertigstellungswert (§7.12) | Fertig: Engine (Fälle `redistribucion-retraso`, `redistribucion-transcurrido` und `valor-ganado`), CLI (`hitos level`, `hitos show`) und Viewer (Schaltfläche unter Ressourcen, Karte und Spalten) |
| Ressourcen auf Sammelvorgängen, Ressourcenauswahl und Auslastungsansicht (§7.9) | Fertig: Engine (Fall `recurso-en-fase`, `fn: "usage"`), Viewer (Auswahl mit Filtern nach Gruppe, Herkunft, Art und Verfügbarkeit; mehrere Zeilen auf einmal; Ansicht Ressourcenauslastung nach Tagen, Wochen oder Monaten; Gantt-Filter nach Ressource) |
| Inkrementelle Neuberechnung | Ausstehend; derzeit wird alles neu berechnet. Mit 10.000 Vorgängen: nativ etwa 0,26 s, im Browser etwa 0,3 s pro Bearbeitung und etwa 0,5 s pro Speichern in `hitos serve` |
| A2A, SMTP-Konnektor | Fertig: Agentenadapter `a2a` (`agentes/`), Konnektor `smtp` für `email.send` mit dem eigenen Mailserver des Benutzers |
| Wochenübersicht (§7.14) | Fertig: Engine (Fälle `semana-*`, `fn: "week"`, `fn: "week_eml"`), CLI (`hitos week`, `--eml`) und Viewer (Ansicht Wochenplan nach Woche oder Person, Verantwortlicher und Blockierung in den Vorgangsinformationen, E-Mail-Entwürfe) |
| Kosten im Zeitverlauf (§7.9, §7.9.1) | Fertig: Ist plus verbleibend, Sätze nach Datum, Überstunden, Ist-Arbeit je Ressource, Fälligkeit, Kosten nach Art und Kosten nach Zeiträumen mit S-Kurve: Engine (Fälle `costo-*`, `tarifa-por-fecha-y-horas-extra`, `trabajo-real-por-recurso`, `fn: "cost_periods"`), CLI (`hitos costs`) und Viewer (Ansicht Kosten) |
| Format- und Engine-Versionen (§3.3) | Fertig: `HIT-E002`, `HIT-Q001` (Fälle `version-*`); ein Cache einer anderen Engine-Version wird neu berechnet |

## Anhang E. Offene Fragen (informativ)

- Standardkalender für Zeitabstände: Verwendet wird der Kalender des Nachfolgers; noch mit Microsoft Project abzugleichen.
- SF mit ALAP und andere Grenzfälle, anhand realer Pläne.
- Der Code `HIT-E014` deckt sowohl ungültige Basiskalender als auch ungültige Beziehungstypen ab; möglicherweise wird ein eigener Code vergeben.
- Export von Verfügbarkeitszeiträumen nach Microsoft Project (derzeit als verloren gemeldet, `HIT-X307`).
- Steuerung des Standards: zunächst ein einzelner Maintainer, später eine Stiftung.
- E-Mail-Anbieter für `email.send` über SMTP hinaus (zum Beispiel Microsoft Graph) und Lesen von Antworten.
- Persistenz in einer Datenbank und die Konfliktregel, wenn sich eine Datei und die Datenbank gleichzeitig ändern.

---

*Spezifikation Hitos 0.1. Text lizenziert unter CC BY 4.0. Code der Referenzimplementierung lizenziert unter der Business Source License 1.1 (siehe `LICENSE`); jede Version wird vier Jahre nach ihrer Veröffentlichung Apache-2.0.*
