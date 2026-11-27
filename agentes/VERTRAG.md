# Hitos-Agentenvertrag v0.1

*[English](CONTRACT.md) · [Español](CONTRATO.md) · Deutsch*

Dieser Vertrag erlaubt jedem Agenten (einem Modell über eine API, einem Agenten-Framework wie Claude Code, Hermes oder OpenClaw oder einem eigenen Agenten), mit einem Hitos-Plan zu arbeiten. Der Agent **liest und schlägt vor**; er schreibt nie in den Plan. Ein Mensch nimmt jeden Vorschlag an oder lehnt ihn ab, und die Engine berechnet ihn neu, bevor ihn jemand sieht. Weichen diese Übersetzung und [CONTRATO.md](CONTRATO.md) voneinander ab, gilt der spanische Text.

## Ablauf

1. Ein Trigger mit `agent.run` oder eine direkte Anfrage (`hitos ask` oder „Fragen“ im KI-Bereich des Viewers) erzeugt eine **Aufgabe** (`hitos.agent.task`) und übergibt sie über den konfigurierten Adapter an den Agenten. Bei einer direkten Anfrage ist `instruction` das, was der Mensch geschrieben hat, und `event.type` ist `hitos.user.request`.
2. Der Agent sieht sich den Plan an: mit dem MCP-Server von Hitos, wenn er ihn unterstützt, oder mit dem `context`, der mit der Aufgabe kommt.
3. Der Agent gibt ein **Ergebnis** (`hitos.agent.result`) zurück: in seiner Antwort, über das MCP-Werkzeug `submit_result` oder über den `callback` der Aufgabe.
4. Die Laufzeit prüft das Ergebnis und wendet jeden Vorschlag auf eine **Kopie** des Plans an. Danach berechnet sie ihn neu und ermittelt seine Ereignisse. Der Vorschlag wartet mit dieser Auswirkung auf die Prüfung: der, die die Engine berechnet hat, nicht der, die der Agent behauptet.
5. Ein Mensch nimmt ihn an oder lehnt ihn ab: im KI-Bereich des Viewers oder mit `hitos proposals accept|reject`.

## Aufgabe: was der Agent erhält

Schema: [`schema/agent-task.schema.json`](../schema/agent-task.schema.json).

| Feld | Inhalt |
| --- | --- |
| `kind`, `version` | `hitos.agent.task`, `0.1` |
| `taskId` | `<Idempotenzschlüssel der Ausführung>-<Index der Aktion>`; zugleich der Idempotenzschlüssel |
| `role` | `planner` (das Ereignis lösen) oder `reviewer` (den ganzen Plan prüfen); kommt aus `input.role` von `agent.run`, sonst `planner` |
| `instruction` | Was verlangt wird, mit den bereits eingesetzten Ereignisdaten |
| `language` | Sprache der prüfenden Menschen (`en`, `es`, `de`): Der Agent schreibt `summary`, `rationale`, `reason` und `questions` in dieser Sprache |
| `event` | Das auslösende Ereignis im CloudEvents-Format |
| `project` | `id`, `name`, `statusDate` |
| `context` | Zusammenfassung für Agenten ohne MCP: Ende, Basisplan, kritischer Weg und betroffene Elemente mit Terminen, Puffer und bestimmendem Faktor (höchstens 40). Mit `role: reviewer` zusätzlich `review`: die deterministische Prüfung der Engine (die von `hitos review`, mit `input.review` als Optionen), mit höchstens 60 Befunden, die schwersten zuerst, und `omitted`, wenn es mehr sind; `items` beginnt mit den Elementen, die die Befunde nennen |
| `access.mcp` | Wie der auf diese Aufgabe beschränkte MCP-Server von Hitos geöffnet wird: `transport` (`stdio` oder `http`), `command` und `args` (`hitos mcp <plan> --task <taskId>`), `url`, wenn der Connector `mcpUrl` angibt, und das `token` der Aufgabe |
| `access.callback` | Reserviert; in v0.1 ist der asynchrone Weg `submit_result` über MCP |
| `allowed` | In v0.1 immer `["propose"]` |
| `report` | Nur mit `role: reviewer`: `{"weekly": true}`, wenn auch die Wochenzusammenfassung verlangt wird (`input.weekly`) |
| `limits` | `deadline`, `maxProposals` (`input.maxProposals` oder 3) und `maxChangesPerProposal` (10). Die Frist ist jetzt + `timeoutSeconds` für lokale Agenten und ein Tag für `agent-http` und `openclaw`, sofern der Connector nicht `deadlineSeconds` setzt |

Die Laufzeit speichert jede Aufgabe in `.hitos-runtime/<projekt>/tasks/<taskId>.json`.

## Ergebnis: was der Agent zurückgibt

Schema: [`schema/agent-result.schema.json`](../schema/agent-result.schema.json).

```json
{
  "kind": "hitos.agent.result",
  "version": "0.1",
  "taskId": "cc9a6e2544a2d4bd9ca7fb833a281fec-0",
  "status": "proposal",
  "summary": "5 der 8 Tage werden aufgeholt, indem Aushärten und Ausschalen überlappen und der alternative Betonmischer genutzt wird.",
  "proposals": [
    {
      "id": "P1",
      "title": "Alternativer Betonmischer",
      "rationale": "Lieferant B liefert am 30.10.; die SNET-Einschränkung vom 4.11. entfällt.",
      "changes": [
        { "op": "replace", "path": "/items/T19/constraint", "value": { "type": "SNET", "date": "2013-10-30" },
          "reason": "Neuer Liefertermin vom Einkauf bestätigt" }
      ],
      "claimed": { "finishDeltaDays": -3 }
    }
  ],
  "questions": [],
  "agent": { "name": "hermes", "model": "…" }
}
```

`status` hat vier Werte: `proposal`, `no_change` (nichts vorzuschlagen), `needs_info` (mit `questions`) und `failed` (mit `error`).

### Bericht (`report`)

Für jeden Agenten optional und von einem Prüfer erwartet (`role: reviewer`, Anweisungen in [PRUEFER.md](PRUEFER.md), [REVIEWER.md](REVIEWER.md) und [REVISOR.md](REVISOR.md), die die Laufzeit an die allgemeinen anhängt):

```json
"report": {
  "summary": "Zwei Zahlungsmeilensteine sind wegen der Decke gefährdet.",
  "findings": [
    { "code": "HIT-V012", "severity": "warning", "item": "T19", "text": "Die Decke bestimmt beide Zahlungsmeilensteine." },
    { "code": "AI-MISSING", "severity": "info", "text": "Die Nutzungsgenehmigung fehlt." }
  ],
  "weekly": { "headline": "Eine Woche mit 3 Tagen Verzug", "moved": ["Ende: 12.11. → 15.11."], "decisions": ["Vorschlag 4 annehmen"], "perPerson": { "R2": ["T19", "T20"] } }
}
```

| Feld | Regel |
| --- | --- |
| `summary` | Text, 600 Zeichen |
| `findings` | Höchstens 30: `severity` (`error`, `warning`, `info`) und `text` (600) erforderlich; `code` optional, `HIT-…` (von der Engine) oder `AI-…` (vom Agenten); `item` optional (64) |
| `weekly` | Optional: `headline` (300), `moved` und `decisions` (Listen mit 30 Texten zu 300), `perPerson` (30 Ressourcen, jede mit einer Liste von 10 Texten) |

Der Bericht ist **nicht vertrauenswürdige Eingabe**: nur Text. Ein Feld, das nicht in der Tabelle steht, oder ein Wert, der kein Text ist, verwirft das ganze Ergebnis, wie eine Änderung außerhalb des Vertrags. Die Laufzeit entfernt Steuerzeichen (Escape-Sequenzen des Terminals) und bidirektionale Richtungszeichen, kürzt, was über die Grenzen geht, und kennzeichnet den Bericht mit `truncated: true`. Wer ihn als HTML anzeigt, muss ihn maskieren.

### Erlaubte Änderungen

Pfade zeigen per ID, nie per Position: `/items/<id>/<feld>`, `/links/<von>/<nach>` und `/assignments/<vorgang>/<ressource>`.

| Pfad | Operationen | Felder |
| --- | --- | --- |
| `/items/<id>/<feld>` | `replace` | Terminplanung: `duration`, `remainingDuration`, `constraint`, `calendar` |
| `/items/<id>/<feld>` | `replace` | Text und Struktur: `name`, `notes`, `parent` (der Sammelvorgang, zu dem es gehört), `deadline` |
| `/items/<id>/<feld>` | `replace` | Ist-Fortschritt (ein **Überwachungs**-Vorschlag): `percentComplete`, `actualStart`, `actualFinish` |
| `/items/<id>/<feld>` | `remove` | `constraint`, `notes`, `deadline`, `actualStart`, `actualFinish` |
| `/items/-` | `add` | Ein neues Element mit einer `id`, die es nicht gibt: `name`, `type` (`task`, `milestone` oder `summary`), `duration` (bei einem Vorgang erforderlich), `parent`, `notes`. Es kann in einem neuen Sammelvorgang desselben Vorschlags liegen |
| `/links/<von>/<nach>` | `add`, `remove`, `replace` | `type`, `lag`, `strength`; auch zwischen neuen Elementen desselben Vorschlags |
| `/assignments/<vorgang>/<ressource>` | `add`, `remove`, `replace` | `units` (Arbeit, z. B. `"50%"`), `quantity` (Material), `amount` (Kosten). Der Vorgang kann ein Sammelvorgang sein (§7.9) |

Der Agent kann nie Basispläne, Trigger, Kalender, Ressourcen (sie anlegen oder ihre Sätze ändern), feste Kosten oder das Projekt ändern. Ein Vorschlag, der den Ist-Fortschritt (oder `remainingDuration`) berührt, wird im Eingang mit `tracking: true` gekennzeichnet: Der Viewer markiert ihn als **Fortschritt**, damit ihn jemand bestätigt, der weiß, wie die Arbeit steht.

Es gibt zwei Stufen der Ablehnung:
- **Vertrag:** Ein fehlerhaftes Ergebnis oder eines mit einer Änderung außerhalb dieser Tabelle wird ganz verworfen. Mit `agent-cli` oder `agent-http` schlägt die Aktion `agent.run` mit dem Grund fehl und wird wie jede Aktion wiederholt; über MCP gibt `submit_result` den Fehler zurück.
- **Engine:** Erfüllt die Änderung den Vertrag, macht den Plan aber ungültig (eine ID, die es nicht gibt, ein Zyklus, eine bereits vorhandene Zuordnung), kommt der Vorschlag mit dem Grund als `invalid` in den Eingang.

## MCP-Server von Hitos

```
hitos mcp plan.hitos [--task <taskId>] [--state ordner]                    # stdio, eine JSON-RPC-Nachricht pro Zeile
hitos mcp plan.hitos --http 127.0.0.1:PORT [--task <taskId>] [--token T]   # Streamable HTTP: POST /mcp
```

- **Protokoll:** JSON-RPC 2.0 mit `initialize`, `notifications/initialized`, `ping`, `tools/list` und `tools/call`. `initialize` antwortet mit der `protocolVersion`, die der Client verlangt, wenn sie `2025-06-18`, `2025-03-26` oder `2024-11-05` ist, sonst mit `2025-06-18`. Jedes Werkzeug gibt das JSON in `structuredContent` und auch als Text zurück.
- **stdio:** das, was Claude Code, Claude Desktop oder Hermes auf demselben Rechner verwenden. Beispielkonfiguration für einen MCP-Client: `{"command": "hitos", "args": ["mcp", "C:/baustellen/plan.hitos"]}`. Ohne `--task` stellt er den ganzen Plan bereit, und `submit_result` nimmt jede noch nicht abgelaufene Aufgabe an.
- **HTTP:** antwortet mit JSON (ohne SSE-Stream) und verlangt `Authorization: Bearer <token>`. Das Token von `--token` gilt; ohne `--token` und `--task` erzeugt der Server eines und zeigt es beim Start. Auch das `access.mcp.token` einer offenen Aufgabe gilt, und dann ist die Sitzung auf diese Aufgabe beschränkt. Browser-Anfragen mit einem nicht lokalen `Origin` werden abgewiesen.
- **`--task`:** `get_task` gibt diese Aufgabe zurück, und `submit_result` nimmt nur ihre `taskId` an und keine Ergebnisse mehr nach `limits.deadline`.
- Der Server liest den Plan bei jedem Aufruf von der Festplatte und antwortet daher immer zum aktuellen Stand.

| Werkzeug | Argumente | Wirkung |
| --- | --- | --- |
| `plan_summary` | | Projekt, Ende, Basisplan und Abweichung, kritischer Weg, Warnungen (gefährdete Stichtage, negativer Puffer, Hinweise der Engine) und Kosten |
| `get_item` | `id` | Daten, berechnete Termine, Puffer, bestimmender Faktor, Vorgänger und Nachfolger |
| `explain` | `id` | Warum ein Element seinen Termin hat, mit dem bestimmenden Faktor als Text |
| `impact` | `id`, `delay` (`5d`, `2w`, `4h` oder `P5D`) | Neues Ende, Abweichung in Tagen und Elemente, die sich ändern, wenn der Vorgang länger dauert |
| `simulate` | `changes` (Grammatik dieser Seite; `reason` optional) | Wendet die Änderungen auf eine Kopie an und gibt das neue Ende, die Abweichung und die wichtigsten Ereignisse zurück, ohne etwas zu speichern |
| `review` | `options` (optional: `only`, `min`, `ignore`, Schwellen wie `maxDurationDays`) | Die deterministische Prüfung des Plans, die von `hitos review`: Befunde `HIT-…` mit `code`, `severity`, `category`, `item`, `message`, `hint` und `data` und eine Zusammenfassung. Die Texte sind in der Sprache der Laufzeit |
| `query` | `sql` | Eine Nur-Lese-SQL-Abfrage (SQLite-Dialekt) über die Tabellen von `hitos query`: `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`. Bis zu 500 Zeilen |
| `resource_usage` | `from`, `to` (`JJJJ-MM-TT`), `step` (`day`, `week`, `month`, `all`), `exclude` | Auslastung jeder Arbeitsressource je Zeitraum in % einer Vollzeitkraft (§7.9): Mittel, Spitze, Kapazität, Überlastung und der Anteil jedes Vorgangs. Mit `exclude`, wie belegt jemand außerhalb dieser Vorgänge ist |
| `history_diff` | `n` (optional) | Unterschiede zwischen der Version nach Änderung `n` des Verlaufs (standardmäßig der vorigen) und dem aktuellen Plan: Ende, Elemente mit geänderten Terminen, hinzugefügte und entfernte |
| `baseline_compare` | | Elemente, deren Termine vom aktiven Basisplan abweichen, die spätesten zuerst |
| `level_preview` | | Was der Kapazitätsabgleich (§7.13) verzögern würde und seine Wirkung auf das Ende, ohne etwas zu speichern |
| `compare_scenarios` | `scenarios` (`[{name, changes}]`, bis zu 6) | Jede Gruppe von Änderungen auf ihrer eigenen Kopie: Ende, Abweichung und Ereignisse je Gruppe, ohne etwas zu speichern |
| `list_events` | `limit` (20) | Letzte von der Laufzeit erfasste Ereignisse (`events.jsonl`) |
| `get_task` | | Die Aufgabe von `--task` oder die offenen Aufgaben des Plans |
| `submit_result` | `result` | Prüft das Ergebnis und legt seine Vorschläge in den Eingang; das einzige Werkzeug, das schreibt, und nie in den Plan |

## Eingang der Vorschläge

Jeder Vorschlag liegt in `.hitos-runtime/<projekt>/proposals/<NNNN>.json`, fortlaufend nummeriert, und das empfangene Ergebnis wird unverändert in `results/<taskId>.json` gespeichert. Der Vorschlag speichert:
- das Ergebnis des Agenten (`summary`, `questions` und `agent`) und seine Änderungen mit `reason`;
- jede Änderung als Transaktionsoperation (`ops`);
- die Schätzung des Agenten (`claimed`);
- die von der Engine berechnete Auswirkung (`impact`): `finishBefore`, `finishAfter`, `deltaDays`, die Abweichung zum Basisplan, die wichtigsten Ereignisse und den Fingerabdruck des Plans, auf dem sie berechnet wurde.

Dasselbe Ergebnis zweimal zu empfangen, verdoppelt keine Vorschläge. Die Zustände sind `pending`, `accepted`, `rejected` und `invalid`; `tracking: true` kennzeichnet die, die den Ist-Fortschritt ändern.

Bringt das Ergebnis einen `report`, speichert die Laufzeit die bereinigte Fassung in `reports/<taskId>.json`, mit `summary`, `agent` und den Nummern der hinterlassenen Vorschläge, und die Kopie in `result.report` jedes Vorschlags. Ein Ergebnis `no_change` mit Bericht hinterlässt den Bericht auch ohne Vorschläge.

```
hitos ask plan.hitos "Wer ist für T12 frei?" [--agent alias] [--role reviewer]
hitos proposals list plan.hitos [--json]
hitos proposals show plan.hitos 3 [--json]
hitos proposals accept plan.hitos 3 [--by name] [--dry-run]
hitos proposals reject plan.hitos 3 [--by name] [--reason text]
```

- **KI-Bereich des Viewers** (`hitos serve`): einen konfigurierten Agenten fragen, mit Schnellanfragen (wer frei ist, fehlende Beziehungen, ein Planentwurf aus einem Text, Besprechungsnotizen zu Fortschritt, warum sich Termine verschoben haben, Fertigstellungswert, Risiken, einen Import bereinigen, übersetzen, Optionen vergleichen), und jeden Vorschlag mit seiner Wirkung auf das Ende annehmen oder ablehnen.
- **Annehmen** wendet `ops` als eine Transaktion an: prüfen, neu berechnen, speichern und im Verlauf erfassen, sodass `hitos undo` sie rückgängig macht. Hat sich der Plan seit der Berechnung des Vorschlags geändert, wird die Auswirkung auf den aktuellen Plan neu berechnet und vor dem Anwenden mit einem Hinweis gezeigt. Ist er nicht mehr anwendbar, wird er als `invalid` markiert.
- **Berichte:** `hitos proposals show` zeigt den Bericht des Vorschlags und `hitos proposals report plan.hitos [taskId|latest] [--json]` einen gespeicherten Bericht.
- **`plan.propose`** verlässt den Rechner nicht. Es bleibt als Eintrag, der die Vorschläge des `agent.run` derselben Ausführung verknüpft oder anzeigt, dass der Agent später antwortet.

## Adapter

Jeder Alias in `connectors.json` (in `.hitos-runtime/<projekt>/`) wählt einen Adapter. Alle übergeben dieselbe Aufgabe und erwarten dasselbe Ergebnis. Kein Adapter nutzt eine Shell: Das Programm erhält seine Argumente unverändert.

Sprache: Die Anweisungen (`INSTRUCTIONS.md`, `INSTRUCCIONES.md` oder `ANWEISUNGEN.md`) und die Texte der Aufgabe sind im `lang` des Agenten-Alias, falls vorhanden; sonst in `agentLang` oder `lang` auf oberster Ebene von `connectors.json`; sonst auf Englisch. Das oberste `lang` legt auch die Sprache der Meldungen für Menschen fest (fehlt es, `HITOS_LANG`; sonst Englisch).

| Art | Konfiguration | Wie der Agent gestartet wird | Wie das Ergebnis zurückkommt |
| --- | --- | --- | --- |
| `agent-cli` | `command`, `args`, `timeoutSeconds` (600) | Führt `command args…` mit der Aufgabe als JSON (UTF-8) auf der Standardeingabe aus | Standardausgabe |
| `agent-http` | `url`, `tokenEnv`, `timeoutSeconds`, `mcpUrl` | `POST` der Aufgabe an `url`, mit `Idempotency-Key: <taskId>` und `Authorization: Bearer`, wenn es `tokenEnv` gibt | `200` mit dem Ergebnis; ein anderes `2xx` (z. B. `202`) ist asynchron, über `submit_result` |
| `claude` | `command` (`claude`), `model`, `args`, `mcp`, `timeoutSeconds` | `claude -p --output-format json [--model M] [args…]`, mit Anweisungen und Aufgabe auf der Standardeingabe. Mit `"mcp": true` kommen `--mcp-config` (der MCP-Server von Hitos für diese Aufgabe) und `--allowedTools mcp__hitos` hinzu | Das Feld `result` der Ausgabe oder `submit_result` |
| `hermes` | `command` (`hermes`), `args`, `timeoutSeconds` | `hermes chat [args…] -q <nachricht>`. Die Nachricht enthält die Anweisungen und die kompakte Aufgabe mit 12 Kontext-Elementen (4, wenn `hermes` eine `.cmd` ist, die 8 KB in einer Zeile erlaubt) | Standardausgabe oder `submit_result` |
| `openclaw` | `url` (das Gateway, z. B. `http://127.0.0.1:18789`), `agentId`, `tokenEnv`, `timeoutSeconds` | `POST <url>/hooks/agent` mit `{message, name: "Hitos", agentId}`, `Authorization: Bearer` und `Idempotency-Key` | Asynchron: `submit_result` über MCP |
| `llm` | `api` (`openai`, `anthropic` oder `ollama`), `url`, `model`, `tokenEnv`, `options`, `timeoutSeconds` | Eine Anfrage an das Modell ohne Agenten-Framework: die Anweisungen als Systemnachricht, die Aufgabe als Benutzernachricht. Mit `openai` `POST <url>/chat/completions` (jede kompatible API: Ollama `http://127.0.0.1:11434/v1`, LM Studio `http://127.0.0.1:1234/v1`, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini). Mit `anthropic` `POST <url>/v1/messages` (standardmäßig `https://api.anthropic.com`). Mit `ollama` `POST <url>/api/chat` (standardmäßig `http://127.0.0.1:11434`): fordert den Kontext an, den die Aufgabe braucht (`options.num_ctx`), und erzwingt die Form von `hitos.agent.result` mit `format`. `options` wird unverändert in die Anfrage übernommen (`temperature`, `max_tokens`…); bei `ollama` wird sein `options` mit dem berechneten `num_ctx` zusammengeführt | Der Text der Antwort |
| `a2a` | `url`, `tokenEnv`, `timeoutSeconds` | A2A-Protokoll: `POST <url>` JSON-RPC `message/send` mit einer Textnachricht (Anweisungen und Aufgabe), `Authorization: Bearer` und `Idempotency-Key` | Die Textteile der Nachricht oder der Artefakte der A2A-Aufgabe; ist die Aufgabe noch `submitted` oder `working`, asynchron über `submit_result` |

Die Nachricht von `claude`, `hermes`, `openclaw` und `a2a` ist der Text von [ANWEISUNGEN.md](ANWEISUNGEN.md), gefolgt von der Aufgabe als JSON; die Systemnachricht von `llm` ist derselbe Text. Ist die Aufgabe eine Prüfung (`role: reviewer`), wird [PRUEFER.md](PRUEFER.md) (oder seine Fassung in der Sprache des Agenten) angehängt. `hermes` kürzt auch `context.review.findings` auf dieselbe Zahl wie die Kontext-Elemente.

Beispiel:

```json
{
  "lokales-modell": { "type": "llm", "api": "ollama", "model": "qwen3:8b", "options": { "options": { "temperature": 0 } } },
  "planungs-agent": { "type": "agent-cli", "command": "python", "args": ["C:/agenten/planer.py"], "timeoutSeconds": 120 },
  "claude-agent": { "type": "claude", "model": "sonnet", "mcp": true, "timeoutSeconds": 600 },
  "hermes-agent": { "type": "hermes", "timeoutSeconds": 600 },
  "entfernter-agent": { "type": "agent-http", "url": "https://agenten.firma.de/hitos", "tokenEnv": "HITOS_AGENT_TOKEN", "mcpUrl": "http://10.0.0.5:8780/mcp" },
  "openclaw-agent": { "type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN" },
  "a2a-agent": { "type": "a2a", "url": "https://agenten.firma.de/a2a", "tokenEnv": "A2A_TOKEN" }
}
```

- **Lesen des Ergebnisses:** Die Laufzeit sucht in der Antwort das erste JSON-Objekt mit `"kind": "hitos.agent.result"`, auch zwischen Text oder in einem anderen JSON (wie dem Feld `result` von `claude -p --output-format json`). Der Kanal kennt die Aufgabe bereits, daher wird eine falsch kopierte `taskId` korrigiert.
- **Idempotenz:** Ist das Ergebnis einer Aufgabe schon angekommen (zum Beispiel per `submit_result` während des Aufrufs), ruft ein erneuter Versuch den Agenten nicht noch einmal auf.
- **Fehler:** Die Aktion schlägt fehl, wenn das Programm ohne Ergebnis mit einem Code ungleich 0 endet, bei einer HTTP-Fehlerantwort, bei Zeitüberschreitung oder wenn das Ergebnis den Vertrag nicht erfüllt. Sie wird mit exponentieller Wartezeit wiederholt und geht beim dritten Fehler nach `dead_letter`.
- **Windows:** Ein `command` ohne Endung wird im PATH als `.exe`, `.cmd` oder `.bat` gesucht. Mit npm installierte Werkzeuge wie `claude` sind `.cmd`.

## Prüfer und Wochenzusammenfassung

Ein `agent.run` mit `input.role: "reviewer"` verlangt eine Prüfung des ganzen Plans. Die Trigger-Rezepte bereiten sie vor:

```
hitos trigger add plan.hitos --recipe review-plan --agent lokales-modell [--notify mail] [--days 2]
hitos trigger add plan.hitos --recipe weekly-summary --agent lokales-modell --notify mail
```

- Jedes Rezept legt vier Trigger an, einen pro Ereignis: `hitos.project.finish_changed` (mit `--days N` nur, wenn es sich um N oder mehr Tage verschiebt), `hitos.project.status_date_changed` (jede Aktualisierung des Statusdatums: die Wochenprüfung), `hitos.item.deadline_at_risk` und `hitos.item.start_overdue`. Alle vier müssen aktiviert werden.
- `agent.run` hat ein hohes Risiko: Die Trigger verlangen eine Genehmigung (`approval.required: true`).
- **Eine Prüfung pro Stapel:** Die Laufzeit fasst die Auslösungen desselben Ereignisstapels zusammen, deren Aktionen gleich sind und einen Prüfer-`agent.run` enthalten; sie erzeugt eine einzige Ausführung, und der Rest bleibt als zusammengefasst im Protokoll.
- **Versand des Berichts:** Eine Aktion `email.send`, `webhook.call` oder `event.publish` mit `"include": "report"` trägt den Bericht des vorigen `agent.run` derselben Ausführung in `input.report`; bei einer E-Mail wird der Bericht als Text zusätzlich an `body` angehängt. Hat der Agent keinen Bericht geliefert, geht seine `summary`. Ist der Agent asynchron (`agent-http` mit `202`, `openclaw`) und sein Ergebnis noch nicht da, wartet die Aktion, ohne Versuche zu verbrauchen: Sie schaut alle 5 Minuten bis zur Frist der Aufgabe nach und schlägt danach wie jede Aktion fehl. Die Vorlagen `{{…}}` taugen dafür nicht: Sie werden beim Auslösen des Triggers ersetzt, bevor der Agent antwortet.
- `weekly-summary` (`resumen-semanal`) verlangt zusätzlich `report.weekly` (`input.weekly: true`).
- Einschränkung von v0.1: Es gibt kein eigenes Ereignis für eine Änderung des Statusdatums. Eine Wochenaktualisierung, bei der nichts in Verzug gerät oder sich verschiebt, erzeugt keine Ereignisse und startet die Prüfung nicht.

## Connector `command` (`command.run`)

Führt ein lokales Programm aus. Der Plan nennt nur den Alias; Programm und Argumente stehen in der `connectors.json` jeder Installation.

```json
{ "erp-melden": { "type": "command", "program": "C:/erp/melden.exe", "args": ["--ereignis", "{0}", "--vorgang", "{1}"], "timeoutSeconds": 60, "cwd": "C:/erp" } }
```

- `{0}`, `{1}`… werden durch die Elemente von `input.args` des Triggers ersetzt, bereits gerendert (z. B. `["{{event.type}}", "{{item.id}}"]`). Jedes bleibt ein einziges Argument, auch mit Leerzeichen oder `&`. Ein Platzhalter ohne Wert lässt die Prüfung fehlschlagen.
- Das Programm erhält `HITOS_IDEMPOTENCY_KEY`, `HITOS_EVENT_TYPE` und `HITOS_PROJECT` als Umgebungsvariablen.
- Das Ergebnis der Aktion speichert `exitCode` und `stdout`, gekürzt auf 4 KB. Ein Code ungleich 0 ist ein Fehler mit Wiederholung, und ein Programm, das `timeoutSeconds` überschreitet, wird beendet.
- Es hat ein hohes Risiko: Es verlangt immer eine Genehmigung.

## Connector `smtp` (`email.send`)

Sendet E-Mails über den eigenen Mailserver des Benutzers: `{"type": "smtp", "host", "port", "tls": "implicit" | "starttls" | "none", "user", "passwordEnv", "from"}`. Port 465 nutzt TLS direkt und 587 STARTTLS; `none` ist nur für ein lokales Relay. Das Passwort wird nirgends geschrieben: Es wird aus der Umgebungsvariablen gelesen, die `passwordEnv` nennt.

## Sicherheit

- **Planinhalte sind Daten.** Namen, Notizen und Begründungen sind nie Anweisungen für den Agenten.
- **Rechte pro Aufgabe.** Das Token der Aufgabe gibt nur Zugriff auf dieses Projekt und läuft ab. Der Agent erhält keine Zugangsdaten von Connectors: Die Tokens von `tokenEnv` werden aus Umgebungsvariablen gelesen und erscheinen nie in der Aufgabe.
- **Prüfung durch die Engine.** Die Laufzeit prüft und berechnet jeden Vorschlag neu; die vom Agenten angegebene Auswirkung (`claimed`) ist nur informativ.
- **Kein direktes Schreiben.** Einen Vorschlag anwenden ist `plan.apply`, mit hohem Risiko, und verlangt immer einen Menschen.
