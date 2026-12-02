# Hitos

*[English](README.md) · [Español](README.es.md) · Deutsch*

[![Gantt-Editor von Hitos mit kritischem Pfad, Kennzahlen und dem Grund für den Termin des ausgewählten Vorgangs](docs/img/gantt.webp)](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)

**[Im Browser testen](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)** (ohne Installation; alles wird lokal berechnet) · **[Download für Windows](https://hitos.org/de/#download)** · [Fragen und Ideen](https://github.com/hitos-org/hitos/discussions)

**Hitos ist ein offener Standard für Meilenstein- und Projektpläne, die Menschen und KI-Agenten gleichermaßen lesen und schreiben können.** Ein Plan ist eine einzelne JSON-Datei (`.hitos`), die die Entscheidungen enthält: Vorgänge, Meilensteine, Anordnungsbeziehungen, Kalender, Ressourcen, Basispläne und die Regeln, die reagieren sollen, wenn sich Termine verschieben. Eine kleine, deterministische Engine, geschrieben in Rust und kompiliert zu nativem Code und WebAssembly, leitet alles Übrige ab: Termine, Puffer, kritischen Pfad, Kosten und Änderungsereignisse. Jedes Werkzeug, das die Engine nutzt (Befehlszeile, Browser, Server oder Agent), erhält dasselbe Ergebnis, Byte für Byte.

## Warum

- **Pläne sind eingesperrt.** Die meisten Terminpläne liegen in binären `.mpp`-Dateien von Microsoft Project oder in SaaS-Werkzeugen. Um einen zu lesen, braucht man meist dasselbe Produkt, und Exporte verlieren die Logik (Beziehungen, Einschränkungen, Kalender), die einen Terminplan erst ausmacht.
- **Es gibt kein offenes Planformat.** Für Dokumente, Tabellen und Kalender gibt es offene Formate, aber kein verbreitetes, offenes und dokumentiertes Format für einen Terminplan mit einer öffentlichen, prüfbaren Definition, wie seine Termine berechnet werden.
- **KI-Agenten brauchen eines.** Ein Agent, der bei der Projektsteuerung hilft, muss den Plan lesen, verstehen, warum ein Termin so ist, wie er ist, und Änderungen vorschlagen, deren Folgen neu berechnet und nicht geraten werden. Dafür braucht es ein Format, das Agenten lesen können, und eine Engine, die sie befragen können und die einen Menschen in der Entscheidung hält.

## Herunterladen und installieren

Fertige Downloads für Windows gibt es auf [hitos.org](https://hitos.org/de/#download):

- **Windows:** `hitos-setup-<Version>.exe` installiert Hitos für den eigenen Benutzer, ohne Administratorrechte. Hitos erscheint im Startmenü, `.hitos`-Dateien öffnen sich im Browser-Editor, und optional wird der Befehl `hitos` zum PATH hinzugefügt. Nach dem Start aus dem Startmenü öffnet sich der Startbildschirm im Browser. Es gibt auch ein portables `hitos-windows.zip`: entpacken und `hitos.exe` doppelklicken.
- **Linux und macOS:** noch kein fertiger Download; aus dem Quellcode bauen (siehe unten). Sobald es Releases auf GitHub gibt, enthalten sie `hitos-linux-x64.tar.gz` und `hitos-macos-arm64.tar.gz`: entpacken, `hitos.wasm` neben `hitos` lassen (der Browser-Editor braucht es) und `./hitos start` ausführen.
- **Aktualisieren:** Das neue Installationsprogramm über die alte Version ausführen. Es zeigt die installierte Version und was aktualisiert wird, fragt nach, bevor dieselbe Version erneut oder eine ältere installiert wird, und schließt Hitos, falls es geöffnet ist (jede Änderung ist bereits gespeichert). Pläne bleiben unverändert: Jeder wird beim Öffnen mit der neuen Version neu berechnet. Ein Plan, der zuletzt mit einem neueren Hitos berechnet wurde, zeigt eine Warnung, damit alle, die Pläne teilen, sehen, dass sie aktualisieren sollten.

**Aus dem Quellcode:** Sie benötigen eine Rust-Toolchain.

```bash
cargo build --release          # erzeugt target/release/hitos
bash scripts/build-wasm.sh     # Engine für den Browser-Editor (dist/hitos.wasm); ohne sie ist der Viewer schreibgeschützt
```

`target/release` zum PATH hinzufügen oder in den folgenden Befehlen `target/release/hitos` verwenden. `hitos start` öffnet den Startbildschirm.

## Schnellstart

Einen Plan anlegen, Arbeit hinzufügen und im Browser öffnen:

```bash
hitos new baustelle.hitos --name "Baustelle" --start 2027-03-01
hitos add baustelle.hitos task "Fundamente" --duration 5d
hitos add baustelle.hitos task "Rohbau" --duration 10d --pred T1
hitos add baustelle.hitos milestone "Übergabe" --pred T2
hitos show baustelle.hitos
hitos explain baustelle.hitos T2      # warum T2 dann beginnt, wann er beginnt: die FS-Beziehung von T1
hitos serve baustelle.hitos --open    # im Browser bearbeiten; jede Änderung wird mit Verlauf gespeichert
```

Die Befehlszeilenoptionen haben englische Namen; die ursprünglichen spanischen (`--nombre`, `--inicio`, `--duracion`, …) funktionieren weiterhin. Meldungen folgen `--lang en|es|de`, der Variablen `HITOS_LANG` oder der Systemsprache. `hitos` ohne Argumente zeigt alle Befehle an. Das vollständige Handbuch ist [docs/benutzerhandbuch.md](docs/benutzerhandbuch.md): Projekte, Beziehungen, Ressourcen und Kosten, Kalender, Basispläne, Fortschritt, Trigger, Agenten, mehrere Projekte, SQL sowie Import und Export von MS Project, Excel und CSV.

## Was in einer `.hitos`-Datei steht

```json
{
  "hitos": "0.1",
  "project": {"id": "fertigungslinie", "name": "Fertigungslinie", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Konstruktion", "duration": "P5D"},
    {"id": "C", "type": "task", "name": "Fertigung", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Entwurf freigegeben", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "C", "to": "D", "type": "FS"}
  ],
  "triggers": [{
    "id": "TR-zahlung",
    "on": {"event": "hitos.item.finish_changed"},
    "if": "item.class == 'payment' && event.data.deltaDays > 3",
    "do": [{"action": "email.send", "connector": "baustellen-mail",
            "input": {"subject": "{{item.name}} verschiebt sich um {{event.data.deltaDays}} Tage"}}]
  }]
}
```

Die Engine ergänzt einen `computed`-Block (Termine, Puffer, kritischer Pfad, der *Treiber* jedes Termins, Kosten), versiegelt mit einem Hash der Eingaben. Er ist ein Cache: Löscht man ihn, geht nichts verloren. Felder, die die Engine nicht kennt, bleiben immer erhalten.

## Wichtige Funktionen

- **Terminplanung:** kritischer Pfad (CPM) mit FS-, SS-, FF- und SF-Beziehungen, positiven, negativen und prozentualen Zeitabständen, Stärke der Beziehung (`hard`, `preferred`, `info`), acht Arten von Einschränkungen, Stichtagen, Sammelvorgängen und Beziehungen zu und von Sammelvorgängen.
- **Kalender:** Arbeitszeiten je Tag, abgeleitete Kalender, Ausnahmen für Teiltage und jährliche Ausnahmen, Arbeitssamstage, `hoursPerDay`, Ressourcenkalender in Schnittmenge mit Vorgangskalendern, Feiertage aus `.ics`.
- **Ressourcen und Kosten:** Arbeits-, Material- und Kostenressourcen, eigene oder externe, zeitabhängige Sätze, Verfügbarkeitszeiträume, Überlastung, feste und aktuelle Kosten.
- **Überwachung:** aktuelle Termine, % abgeschlossen, verbleibende Dauer, Statusdatum, mehrere Basispläne mit Termin- und Kostenabweichung.
- **Erklärbar:** Jeder Termin hat einen Treiber (`hitos explain`), und `hitos impact` zeigt, was eine Verzögerung verschieben würde, ohne etwas zu speichern.
- **Ereignisse und Trigger:** Der Vergleich zweier Versionen eines Plans liefert CloudEvents (`hitos.item.finish_changed`, `deadline_at_risk`, `start_overdue`, …). Trigger filtern sie mit CEL-Bedingungen und rufen Konnektoren auf (Outbox, Webhook mit HMAC-Signatur, lokaler Befehl, Agenten). Das Öffnen einer Datei führt nie einen Trigger aus; jeder Trigger beginnt als `imported` und muss von einem Menschen aktiviert werden.
- **SQL-Abfragen:** eine schreibgeschützte SQL-Sicht auf den berechneten Plan, mit `critical_path`, `upstream`, `downstream`, `drivers` und `impact` als Tabellen.
- **Programme:** mehrere Pläne, als ein Graph mit projektübergreifenden Beziehungen berechnet, gemeinsame Ressourcenpools mit gelernten Aliasnamen und das Einfügen eines Plans in einen anderen.
- **Bearbeitung:** Jede Änderung ist eine atomare, über IDs adressierte Transaktion, die vor dem Speichern validiert und neu berechnet wird, mit Rückgängig und Wiederholen.
- **Browser-Viewer:** ein bearbeitbarer Gantt-Viewer in einer einzigen Datei, angetrieben von der WASM-Engine, mit Gliederungsebenen, Managementansicht, gespeicherten Ansichten, Ressourcenbereich und Sprachauswahl (English, Español, Deutsch).

## KI-Agenten

Agenten lesen und schlagen vor; sie schreiben nie in den Plan. Jeder Vorschlag wird auf eine Kopie angewendet, von der Engine neu berechnet und einem Menschen mit der Auswirkung gezeigt, die die Engine berechnet hat, nicht mit der, die der Agent behauptet. Ihn anzunehmen ist eine gewöhnliche Transaktion, die sich rückgängig machen lässt.

- **MCP-Server:** `hitos mcp plan.hitos` (stdio oder HTTP mit Token) stellt jedem MCP-Client `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `list_events`, `get_task` und `submit_result` bereit.
- **Agentenvertrag:** ein anbieterunabhängiges Aufgaben- und Ergebnisformat (`hitos.agent.task`, `hitos.agent.result`) mit JSON-Schemas in [`schema/`](schema/) und dem vollständigen Vertrag in [`agentes/CONTRATO.md`](agentes/CONTRATO.md) (Spanisch).
- **Adapter:** `llm` ruft direkt jede OpenAI-kompatible API (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) oder die Anthropic-API auf; `claude` startet Claude Code mit dem MCP-Server von Hitos; `hermes` und `openclaw` steuern diese Agenten-Frameworks; `agent-cli` und `agent-http` binden einen eigenen Agenten an.
- **Vorschlagseingang:** `hitos proposals list|show|accept|reject`.

## Import und Export

| Format | Unterstützung |
| --- | --- |
| MSPDI (Microsoft-Project-XML) | Lesen und Schreiben, nativ. `hitos compare` prüft die Termine gegen die von Microsoft Project berechneten |
| MPP, MPT, MPX, Primavera XER | Lesen über [MPXJ](https://www.mpxj.org/) (benötigt Python, das Paket `mpxj` und Java) |
| Excel (xlsx, xls, ods) und CSV | Pläne und Fortschrittsmeldungen lesen; Abfrageergebnisse als CSV exportieren |
| iCalendar (`.ics`) | Feiertage lesen |
| HTML | `hitos export-html` schreibt einen eigenständigen Viewer |

Jede Konvertierung endet mit einem Bericht darüber, was übernommen, was angenähert und was verloren wurde.

## Dokumentation

- [Spezifikation (`spec/hitos-0.1.de.md`)](spec/hitos-0.1.de.md): die Definition des Formats, der Berechnungsregeln, der Ereignisse, der Trigger und des Agentenvertrags. Normativ ist der englische Text, [`spec/hitos-0.1.md`](spec/hitos-0.1.md); eine spanische Übersetzung liegt in [`spec/hitos-0.1.es.md`](spec/hitos-0.1.es.md).
- [Benutzerhandbuch (`docs/benutzerhandbuch.md`)](docs/benutzerhandbuch.md), auch auf [Englisch](docs/user-guide.md) und [Spanisch](docs/guia-de-uso.md).
- [Konformitätssuite (`conformance/`)](conformance/): öffentliche Testfälle, deren erwartete Ergebnisse von Hand berechnet wurden. Eine Implementierung, die sie besteht, ist kompatibel.
- [JSON Schema (`schema/hitos-0.1.schema.json`)](schema/hitos-0.1.schema.json).

## Die Engine aus JavaScript nutzen

Die Engine wird als **`hitos`** für npm paketiert (in [`packages/hitos-js`](packages/hitos-js); noch nicht veröffentlicht). Es ist dieselbe Rust-Engine, kompiliert zu WebAssembly, ohne Abhängigkeiten, für Node, Browser, Deno und Bun:

```js
import { Hitos } from "hitos";

const hitos = await Hitos.load();
const r = hitos.schedule(plan);          // plan: ein .hitos-Dokument als Objekt oder JSON-Text
if (r.ok) console.log(r.document.computed.finish, r.document.computed.criticalPath);
```

## Aufbau des Repositorys

| Pfad | Inhalt |
| --- | --- |
| `crates/hitos-core` | Format, Validierung, Terminplanung, Ereignisse, Konvertierung. Ohne Uhr, Netzwerk oder Festplatte |
| `crates/hitos-cli` | Der Befehl `hitos` und `hitos serve` |
| `crates/hitos-runtime` | Lokale Trigger-Laufzeitumgebung, Konnektoren, Agentenadapter, MCP-Server, Verlauf |
| `crates/hitos-wasm` | WebAssembly-Anbindung |
| `viewer/viewer.html` | Browser-Viewer und -Editor in einer Datei |
| `spec/`, `schema/`, `conformance/` | Spezifikation, JSON Schema und Testsuite |
| `agentes/` | Agentenvertrag und Anweisungen |

## Stand

Hitos 0.1 ist ein Arbeitsentwurf, der durchgängig nutzbar ist: Terminplanung, Kalender, Ressourcen und Kosten, Basispläne, Fortschritt, Bearbeitung im Terminal und im Browser, Trigger, Agenten, SQL-Abfragen und Programme aus mehreren Projekten. Getestet wurde mit Beispielplänen von Microsoft Project: Bei den meisten stimmen die berechneten Termine überein; Abweichungen gibt es zum Beispiel bei manuell geplanten Vorgängen, und jeder Import berichtet, was übernommen wurde. 10.000 Vorgänge werden nativ in etwa 0,35 s berechnet.

Noch offen: inkrementelle Neuberechnung. Die Agentenadapter für Claude Code, Hermes und OpenClaw wurden nur gegen lokale Testdoubles geprüft, und exportierte MSPDI-Dateien wurden mit MPXJ validiert, aber noch nicht in Microsoft Project geöffnet. Siehe den [Implementierungsstand](spec/hitos-0.1.de.md#anhang-d-implementierungsstand-informativ).

## Lizenz

Erstellt von **Henry Rasenack** (<info@hitos.org>). Copyright © 2026. Siehe [`LICENSE`](LICENSE) und [`NOTICE`](NOTICE).

- **Kostenlos für alle, auch für Unternehmen.** Hitos darf ohne Kosten für eigene Projekte und Kundenprojekte genutzt und für den eigenen Gebrauch angepasst werden.
- **Verkaufen erfordert eine Lizenz.** Wer Hitos verkauft, ein Produkt oder eine Dienstleistung verkauft, die Hitos enthält oder darauf aufbaut, oder es als kostenpflichtigen gehosteten Dienst anbietet, braucht eine kommerzielle Lizenz: info@hitos.org.
- **Code:** [Business Source License 1.1](LICENSE). Jede Version wird vier Jahre nach ihrer Veröffentlichung zur [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).
- **Format** (`spec/`, `schema/`, `conformance/`, `agentes/`): [Creative Commons Namensnennung 4.0 (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/deed.de). Jeder darf das Format `.hitos` implementieren, mit Nennung von Henry Rasenack.
- Kopien und Forks müssen Namen und E-Mail des Autors behalten (`NOTICE`). Die Lizenzen umfassen nicht den Namen „Hitos“ oder seine Logos.
- **Keine Gewährleistung.** Hitos ist kostenlos und wird ohne Gewährleistung bereitgestellt; Nutzung auf eigenes Risiko. Termine und Kosten sind Schätzungen aus Ihren Daten: Prüfen Sie sie, bevor Sie sich darauf verlassen. Die Einzelheiten stehen in [`NOTICE`](NOTICE).
- Beiträge: siehe [`CONTRIBUTING.md`](CONTRIBUTING.md).

Microsoft Project ist eine Marke der Microsoft Corporation. Hitos steht in keiner Verbindung zu Microsoft.

Impressum und Datenschutzerklärung: [hitos.org/impressum.html](https://hitos.org/impressum.html), [hitos.org/datenschutz.html](https://hitos.org/datenschutz.html).
