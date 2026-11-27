# Hitos-Schnellstart

Für alle, die von MS Project kommen und im Browser arbeiten. Jede Änderung wird automatisch gespeichert und lässt sich rückgängig machen (Strg+Z). Das vollständige Handbuch mit den Befehlen ist `docs/benutzerhandbuch.md`.

## Erste Schritte

- Doppelklick auf `hitos.exe`: Die Startseite öffnet sich im Browser. Zum Beenden **Beenden** drücken oder das schwarze Fenster schließen.
- **Neuer Plan**: Name, Anfangsdatum, Arbeitszeit, Währung und auf Wunsch ein anderer Plan oder eine Vorlage als Grundlage.
- **Meine Pläne**: öffnen, umbenennen, duplizieren, als Vorlage speichern oder löschen (er landet unter „Zuletzt gelöscht“ und lässt sich wiederherstellen). Jeder Plan zeigt sein Ende, den Verzug gegenüber dem Basisplan und ob ihn gerade jemand bearbeitet.
- **Importieren**: eine MS Project-XML-Datei (Datei › Speichern unter › XML-Format) oder eine Excel- oder CSV-Tabelle mit Namen und Dauern.

## Von MS Project zu Hitos

| In MS Project | In Hitos |
| --- | --- |
| In die Tabelle schreiben, Einfg, Entf | Genauso. Die leere letzte Zeile legt Vorgänge an |
| Einrücken (Alt+Umschalt+→) | Tab auf dem Namen oder die Schaltfläche Einrücken |
| Vorgänge verknüpfen (Strg+F2) | Genauso; auch durch Ziehen des kleinen Kreises am Balkenende |
| Informationen zum Vorgang (Umschalt+F2) | Genauso; auch Doppelklick auf die Zeilennummer |
| Ressourcennamen `Ana[50%]` | Genauso, oder Doppelklick auf die Zelle für die Auswahl mit Filtern |
| Ressource: Einsatz | Schaltfläche **Ressourcenauslastung** neben **Gantt** |
| Alle abgleichen | **Ressourcen abgleichen** im Ressourcenbereich |
| Basisplan festlegen | Bereich **Basispläne** |
| Projekt aktualisieren | Statusdatum und **Aktualisieren bis** in der Leiste |
| Überwachungs-Gantt, Fortschrittslinie | Zeile **Anzeigen**: Basisplan, Fortschrittslinie |
| Zeitachse | Zeile **Anzeigen**: Zeitachse |
| Periodischer Vorgang | Schaltfläche **Periodischer Vorgang…** |
| Suchen | Strg+F |
| Vorgänge kopieren und einfügen | Strg+C / Strg+V, auch zwischen Plänen |
| Notizen | Rechter Bereich oder Informationen zum Vorgang |
| Drucken, als XML speichern | **Drucken**; **Exportieren** (MS Project, CSV, .hitos) |

## Schnell bearbeiten

- Überschreiben einer Zelle bearbeitet sie; Enter geht nach unten, Tab zur nächsten Zelle.
- Mehrere Zeilen aus Excel auf einem Namen einfügen legt je Zeile einen Vorgang an (mit Dauer, wenn sie in der zweiten Spalte steht).
- Ziehen eines Balkens verschiebt seinen Anfang; sein rechter Rand ändert das Ende. Ziehen der Zeilennummer verschiebt die Zeile.
- Strg+D kopiert den Wert der ersten gewählten Zeile in die übrigen; Strg+Enter wendet das Eingegebene auf alle gewählten Zeilen an.
- Klick auf einen Spaltenkopf sortiert; das Feld **Filtern…** lässt nur Zeilen mit einem Text stehen.
- Rechtsklick auf eine Zeile: einfügen, kopieren, ausschneiden, einfügen, einrücken, verknüpfen, Ressourcen, Informationen.
- F1: alle Tastenkürzel.

## Ressourcen

- Gruppe oder Abteilung jeder Person im Ressourcenbereich; die Auswahl filtert nach Gruppe, intern oder extern und verfügbar im Zeitraum.
- Eine Bauleitung wird der ganzen Phase zugeordnet: Sie arbeitet diesen Prozentsatz über die gesamte Phase.
- **Ressourcenauslastung**: jede Person nach Tagen, Wochen oder Monaten; rot, wo sie ihre Kapazität überschreitet.
- **Wochenplan**: die Vorgänge dieser und der nächsten Woche mit ausführender Person, Verantwortlichem und Status (erledigt, in Arbeit, verspätet, wartet, blockiert); nach Verantwortlichem oder Ressource je ein E-Mail-Entwurf.

## Überwachung

- **Statusdatum** und **% abgeschlossen** jedes Vorgangs eintragen; **Aktualisieren bis** markiert, was erledigt sein sollte.
- Mit Statusdatum und Basisplan mit Kosten zeigt die Karte **Fertigstellungswert** SPI, CPI und die Kostenprognose.
- **Prüfung** zeigt Vorgänge ohne Nachfolger, überlastete Ressourcen, gefährdete Termine und mehr.

## Speichern und teilen

- Jede Änderung wird in der `.hitos`-Datei gespeichert. **Verlauf** zeigt alle Änderungen, wer sie wann gemacht hat, und erlaubt, zu einer Version zurückzukehren oder sie zu vergleichen.
- **Teilen…** lädt eine Kopie ohne vertrauliche Daten herunter (Kosten, E-Mails, Notizen).
- **Statusbericht** erstellt eine Zusammenfassung zum Drucken oder als PDF.
