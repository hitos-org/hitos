# Contrato de agentes Hitos v0.1

*[English](CONTRACT.md) · Español · [Deutsch](VERTRAG.md)*

Este contrato permite que cualquier agente (un modelo por API, un motor de agentes como Claude Code, Hermes u OpenClaw, o un agente propio) trabaje sobre un plan Hitos. El agente **lee y propone**; nunca escribe en el plan. Una persona acepta o rechaza cada propuesta, y el motor la recalcula antes de que nadie la vea.

## Flujo

1. Un trigger con `agent.run`, o una petición directa (`hitos ask`, o «Preguntar» en el panel IA del visor), crea una **tarea** (`hitos.agent.task`) y la entrega al agente por el adaptador configurado. En una petición directa, `instruction` es lo que escribió la persona y `event.type` es `hitos.user.request`.
2. El agente consulta el plan: con el servidor MCP de Hitos, si lo admite, o con el `context` que trae la tarea.
3. El agente devuelve un **resultado** (`hitos.agent.result`): en la respuesta, por la herramienta MCP `submit_result` o por el `callback` de la tarea.
4. El runtime valida el resultado y aplica cada propuesta sobre una **copia** del plan. Después la recalcula y calcula sus eventos. La propuesta queda pendiente de revisión con ese impacto, que es el que calculó el motor, no el que dice el agente.
5. Una persona la acepta o la rechaza: en el panel IA del visor o con `hitos proposals accept|reject`.

## Tarea: lo que recibe el agente

Esquema: [`schema/agent-task.schema.json`](../schema/agent-task.schema.json).

| Campo | Contenido |
| --- | --- |
| `kind`, `version` | `hitos.agent.task`, `0.1` |
| `taskId` | `<clave de idempotencia de la ejecución>-<índice de la acción>`; es también la clave de idempotencia |
| `role` | `planner` (resolver el evento) o `reviewer` (revisar el plan entero); viene de `input.role` del `agent.run`, `planner` si falta |
| `instruction` | Lo que se pide, ya con los datos del evento sustituidos |
| `language` | Idioma de las personas que revisan (`en`, `es`, `de`): el agente escribe `summary`, `rationale`, `reason` y `questions` en ese idioma |
| `event` | El evento que lo disparó, en formato CloudEvents |
| `project` | `id`, `name`, `statusDate` |
| `context` | Resumen para agentes sin MCP: fin, línea base, ruta crítica y elementos afectados con fechas, holgura y factor determinante (40 como mucho). Con `role: reviewer`, además `review`: la revisión determinista del motor (la de `hitos review`, con `input.review` como opciones), con 60 hallazgos como mucho, los más graves primero, y `omitted` si quedan más; y `items` empieza por los elementos que nombran los hallazgos |
| `access.mcp` | Cómo abrir el servidor MCP de Hitos limitado a esta tarea: `transport` (`stdio` o `http`), `command` y `args` (`hitos mcp <plan> --task <taskId>`), `url` si el conector declara `mcpUrl`, y el `token` de la tarea |
| `access.callback` | Reservado; en v0.1 la vía asíncrona es `submit_result` por MCP |
| `allowed` | Siempre `["propose"]` en v0.1 |
| `report` | Solo con `role: reviewer`: `{"weekly": true}` si se pide también el resumen semanal (`input.weekly`) |
| `limits` | `deadline`, `maxProposals` (`input.maxProposals`, o 3) y `maxChangesPerProposal` (10). El plazo es ahora + `timeoutSeconds` para agentes locales y un día para `agent-http` y `openclaw`, salvo que el conector fije `deadlineSeconds` |

El runtime guarda cada tarea en `.hitos-runtime/<proyecto>/tasks/<taskId>.json`.

## Resultado: lo que devuelve el agente

Esquema: [`schema/agent-result.schema.json`](../schema/agent-result.schema.json).

```json
{
  "kind": "hitos.agent.result",
  "version": "0.1",
  "taskId": "cc9a6e2544a2d4bd9ca7fb833a281fec-0",
  "status": "proposal",
  "summary": "Se recuperan 5 de los 8 días solapando el curado con el desencofrado y pidiendo la hormigonera alternativa.",
  "proposals": [
    {
      "id": "P1",
      "title": "Hormigonera alternativa",
      "rationale": "El proveedor B entrega el 30-10; la restricción SNET del 4-11 deja de aplicar.",
      "changes": [
        { "op": "replace", "path": "/items/T19/constraint", "value": { "type": "SNET", "date": "2013-10-30" },
          "reason": "Nueva fecha de entrega confirmada por compras" }
      ],
      "claimed": { "finishDeltaDays": -3 }
    }
  ],
  "questions": [],
  "agent": { "name": "hermes", "model": "…" }
}
```

`status` admite cuatro valores: `proposal`, `no_change` (no hay nada que proponer), `needs_info` (con `questions`) y `failed` (con `error`).

### Informe (`report`)

Opcional para cualquier agente y lo que se espera de un revisor (`role: reviewer`, instrucciones en [REVISOR.md](REVISOR.md), [REVIEWER.md](REVIEWER.md) y [PRUEFER.md](PRUEFER.md), que el runtime añade a las generales):

```json
"report": {
  "summary": "Dos hitos de pago están en riesgo por el forjado.",
  "findings": [
    { "code": "HIT-V012", "severity": "warning", "item": "T19", "text": "El forjado manda sobre los dos hitos de pago." },
    { "code": "AI-MISSING", "severity": "info", "text": "Falta la licencia de primera ocupación." }
  ],
  "weekly": { "headline": "Semana con 3 días de retraso", "moved": ["Fin: 12-11 → 15-11"], "decisions": ["Aceptar la propuesta 4"], "perPerson": { "R2": ["T19", "T20"] } }
}
```

| Campo | Regla |
| --- | --- |
| `summary` | Texto, 600 caracteres |
| `findings` | 30 como mucho: `severity` (`error`, `warning`, `info`) y `text` (600) obligatorios; `code` opcional, `HIT-…` (del motor) o `AI-…` (del agente); `item` opcional (64) |
| `weekly` | Opcional: `headline` (300), `moved` y `decisions` (listas de 30 textos de 300), `perPerson` (30 recursos, cada uno con una lista de 10 textos) |

El informe es **dato no fiable**: solo texto. Un campo que no está en la tabla o un valor que no es texto rechaza el resultado entero, como un cambio fuera de contrato. El runtime quita los caracteres de control (secuencias de escape de la terminal) y las marcas de dirección bidireccional, recorta lo que pase de los límites y marca el informe con `truncated: true`. Quien lo muestre en HTML debe escaparlo.

### Cambios permitidos

Las rutas apuntan por ID, nunca por posición: `/items/<id>/<campo>`, `/links/<desde>/<hasta>` y `/assignments/<tarea>/<recurso>`.

| Ruta | Operaciones | Campos |
| --- | --- | --- |
| `/items/<id>/<campo>` | `replace` | Programación: `duration`, `remainingDuration`, `constraint`, `calendar` |
| `/items/<id>/<campo>` | `replace` | Texto y estructura: `name`, `notes`, `parent` (el resumen al que pertenece), `deadline` |
| `/items/<id>/<campo>` | `replace` | Avance real (propuesta de **seguimiento**): `percentComplete`, `actualStart`, `actualFinish` |
| `/items/<id>/<campo>` | `remove` | `constraint`, `notes`, `deadline`, `actualStart`, `actualFinish` |
| `/items/-` | `add` | Un elemento nuevo con `id` que no exista: `name`, `type` (`task`, `milestone` o `summary`), `duration` (obligatoria en una tarea), `parent`, `notes`. Puede ir dentro de un resumen nuevo de la misma propuesta |
| `/links/<desde>/<hasta>` | `add`, `remove`, `replace` | `type`, `lag`, `strength`; también entre elementos nuevos de la misma propuesta |
| `/assignments/<tarea>/<recurso>` | `add`, `remove`, `replace` | `units` (trabajo, p. ej. `"50%"`), `quantity` (material), `amount` (costo). La tarea puede ser un resumen (§7.9) |

El agente nunca puede cambiar líneas base, triggers, calendarios, recursos (crearlos ni cambiar sus tarifas), costos fijos ni el proyecto. Una propuesta que toca el avance real (o `remainingDuration`) queda marcada `tracking: true` en la bandeja: el visor la señala como **avance**, para que la confirme quien sabe cómo va la obra.

Hay dos niveles de rechazo:
- **Contrato:** un resultado mal formado, o con un cambio fuera de esta tabla, se rechaza entero. Con `agent-cli` o `agent-http`, la acción `agent.run` falla con el motivo y se reintenta como cualquier acción; por MCP, `submit_result` devuelve el error.
- **Motor:** si el cambio cumple el contrato pero deja el plan inválido (un ID que no existe, un ciclo, una asignación que ya existe), la propuesta entra en la bandeja como `invalid`, con el motivo.

## Servidor MCP de Hitos

```
hitos mcp plan.hitos [--task <taskId>] [--state carpeta]                    # stdio, un mensaje JSON-RPC por línea
hitos mcp plan.hitos --http 127.0.0.1:PUERTO [--task <taskId>] [--token T]  # Streamable HTTP: POST /mcp
```

- **Protocolo:** JSON-RPC 2.0 con `initialize`, `notifications/initialized`, `ping`, `tools/list` y `tools/call`. `initialize` responde con la `protocolVersion` que pide el cliente si es `2025-06-18`, `2025-03-26` o `2024-11-05`, y si no, con `2025-06-18`. Cada herramienta devuelve el JSON en `structuredContent` y también como texto.
- **stdio:** es lo que usan Claude Code, Claude Desktop o Hermes en la misma máquina. Configuración de ejemplo para un cliente MCP: `{"command": "hitos", "args": ["mcp", "C:/obras/plan.hitos"]}`. Sin `--task` sirve el plan entero, y `submit_result` acepta cualquier tarea que no haya caducado.
- **HTTP:** responde JSON (sin flujo SSE) y exige `Authorization: Bearer <token>`. Vale el token de `--token`; si no se da `--token` ni `--task`, el servidor genera uno y lo muestra al arrancar. También vale el `access.mcp.token` de una tarea abierta, y entonces la sesión queda limitada a esa tarea. Rechaza las peticiones de navegador con un `Origin` que no sea local.
- **`--task`:** `get_task` devuelve esa tarea, y `submit_result` solo admite su `taskId` y deja de aceptar resultados al pasar `limits.deadline`.
- El servidor lee el plan del disco en cada llamada, así que siempre responde sobre el estado actual.

| Herramienta | Argumentos | Efecto |
| --- | --- | --- |
| `plan_summary` | | Proyecto, fin, línea base y variación, ruta crítica, alertas (fechas límite en riesgo, holgura negativa, avisos del motor) y costo |
| `get_item` | `id` | Datos, fechas calculadas, holgura, factor determinante, predecesoras y sucesoras |
| `explain` | `id` | Por qué un elemento tiene su fecha, con el factor determinante en texto |
| `impact` | `id`, `delay` (`5d`, `2sem`, `4h` o `P5D`) | Nuevo fin, delta en días y elementos que cambian si la tarea dura más |
| `simulate` | `changes` (gramática de esta página; `reason` opcional) | Aplica los cambios a una copia y devuelve el nuevo fin, el delta y los eventos principales, sin guardar nada |
| `review` | `options` (opcional: `only`, `min`, `ignore`, umbrales como `maxDurationDays`) | La revisión determinista del plan, la de `hitos review`: hallazgos `HIT-…` con `code`, `severity`, `category`, `item`, `message`, `hint` y `data`, y un resumen. Los textos van en el idioma del runtime |
| `query` | `sql` | Una consulta SQL de solo lectura (dialecto SQLite) sobre las tablas de `hitos query`: `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`. Hasta 500 filas |
| `resource_usage` | `from`, `to` (`AAAA-MM-DD`), `step` (`day`, `week`, `month`, `all`), `exclude` | Carga de cada recurso de trabajo por periodo en % de una persona a jornada completa (§7.9): media, pico, capacidad, sobreasignación y la parte de cada tarea. Con `exclude`, lo ocupado que está alguien fuera de esas tareas |
| `history_diff` | `n` (opcional) | Diferencias entre la versión tras el cambio `n` del historial (por defecto, la anterior) y el plan actual: fin, elementos con fechas cambiadas, añadidos y quitados |
| `baseline_compare` | | Elementos cuyas fechas difieren de la línea base activa, los más atrasados primero |
| `level_preview` | | Lo que retrasaría la redistribución de recursos (§7.13) y su efecto en el fin, sin guardar nada |
| `compare_scenarios` | `scenarios` (`[{name, changes}]`, hasta 6) | Cada conjunto de cambios aplicado a su propia copia: fin, delta y eventos de cada uno, sin guardar nada |
| `list_events` | `limit` (20) | Últimos eventos registrados por el runtime (`events.jsonl`) |
| `get_task` | | La tarea de `--task`, o las tareas abiertas del plan |
| `submit_result` | `result` | Valida el resultado y deja sus propuestas en la bandeja; es la única herramienta que escribe, y nunca en el plan |

## Bandeja de propuestas

Cada propuesta vive en `.hitos-runtime/<proyecto>/proposals/<NNNN>.json`, con un número correlativo, y el resultado recibido se guarda tal cual en `results/<taskId>.json`. La propuesta guarda:
- el resultado del agente (`summary`, `questions` y `agent`) y sus cambios con `reason`;
- cada cambio convertido en operación de transacción (`ops`);
- lo que estima el agente (`claimed`);
- el impacto que calculó el motor (`impact`): `finishBefore`, `finishAfter`, `deltaDays`, la variación contra la línea base, los eventos principales y la huella del plan sobre el que se calculó.

Recibir dos veces el mismo resultado no duplica propuestas. Los estados son `pending`, `accepted`, `rejected` e `invalid`; `tracking: true` marca las que cambian el avance real.

Si el resultado trae `report`, el runtime guarda la versión saneada en `reports/<taskId>.json`, con el `summary`, el `agent` y los números de las propuestas que dejó, y la copia en `result.report` de cada propuesta. Un resultado `no_change` con informe deja el informe aunque no haya propuestas.

```
hitos ask plan.hitos "¿Quién está libre para T12?" [--agente alias] [--rol reviewer]
hitos proposals list plan.hitos [--json]
hitos proposals show plan.hitos 3 [--json]
hitos proposals accept plan.hitos 3 [--by nombre] [--dry-run]
hitos proposals reject plan.hitos 3 [--by nombre] [--motivo texto]
```

- **Panel IA del visor** (`hitos serve`): preguntar a un agente configurado, con peticiones rápidas (quién está libre, relaciones que faltan, borrador de plan a partir de un texto, notas de reunión a avance, por qué se movieron las fechas, valor ganado, riesgos, limpiar una importación, traducir, comparar opciones), y aceptar o rechazar cada propuesta viendo su efecto en el fin.
- **Aceptar** aplica `ops` como una transacción: valida, recalcula, guarda y la registra en el historial, así que `hitos undo` la revierte. Si el plan cambió desde que se calculó la propuesta, recalcula el impacto sobre el plan actual y lo muestra con un aviso antes de aplicarla. Si ya no es aplicable, la marca `invalid`.
- **Informes:** `hitos proposals show` muestra el informe de la propuesta y `hitos proposals report plan.hitos [taskId|latest] [--json]` muestra un informe guardado.
- **`plan.propose`** no sale de la máquina. Queda como registro que enlaza las propuestas que dejó el `agent.run` de la misma ejecución, o indica que el agente responderá más tarde.

## Adaptadores

Cada alias de `connectors.json` (en `.hitos-runtime/<proyecto>/`) elige un adaptador. Todos entregan la misma tarea y esperan el mismo resultado. Ningún adaptador usa una shell: el programa recibe sus argumentos tal cual.

Idioma: las instrucciones (`INSTRUCTIONS.md`, `INSTRUCCIONES.md` o `ANWEISUNGEN.md`) y los textos de la tarea van en el `lang` del alias de agente, si lo tiene; si no, en `agentLang` o `lang` de la raíz de `connectors.json`; si no, en inglés. `lang` de la raíz fija también el idioma de los mensajes para personas (si falta, `HITOS_LANG`; si no, inglés).

| Tipo | Configuración | Cómo se lanza el agente | Cómo vuelve el resultado |
| --- | --- | --- | --- |
| `agent-cli` | `command`, `args`, `timeoutSeconds` (600) | Ejecuta `command args…` con la tarea en JSON (UTF-8) por la entrada estándar | Salida estándar |
| `agent-http` | `url`, `tokenEnv`, `timeoutSeconds`, `mcpUrl` | `POST` de la tarea a `url`, con `Idempotency-Key: <taskId>` y `Authorization: Bearer` si hay `tokenEnv` | `200` con el resultado; otro `2xx` (p. ej. `202`) es asíncrono, por `submit_result` |
| `claude` | `command` (`claude`), `model`, `args`, `mcp`, `timeoutSeconds` | `claude -p --output-format json [--model M] [args…]`, con las instrucciones y la tarea por la entrada estándar. Con `"mcp": true` añade `--mcp-config` (el servidor MCP de Hitos para esa tarea) y `--allowedTools mcp__hitos` | El campo `result` de la salida, o `submit_result` |
| `hermes` | `command` (`hermes`), `args`, `timeoutSeconds` | `hermes chat [args…] -q <mensaje>`. El mensaje lleva las instrucciones y la tarea compacta, con 12 elementos de contexto (4 si `hermes` es un `.cmd`, que admite 8 KB en una sola línea) | Salida estándar, o `submit_result` |
| `openclaw` | `url` (el gateway, p. ej. `http://127.0.0.1:18789`), `agentId`, `tokenEnv`, `timeoutSeconds` | `POST <url>/hooks/agent` con `{message, name: "Hitos", agentId}`, `Authorization: Bearer` e `Idempotency-Key` | Asíncrono: `submit_result` por MCP |
| `llm` | `api` (`openai`, `anthropic` u `ollama`), `url`, `model`, `tokenEnv`, `options`, `timeoutSeconds` | Una petición al modelo, sin marco de agentes: las instrucciones como mensaje de sistema y la tarea como mensaje del usuario. Con `openai`, `POST <url>/chat/completions` (cualquier API compatible: Ollama `http://127.0.0.1:11434/v1`, LM Studio `http://127.0.0.1:1234/v1`, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini). Con `anthropic`, `POST <url>/v1/messages` (por defecto `https://api.anthropic.com`). Con `ollama`, `POST <url>/api/chat` (por defecto `http://127.0.0.1:11434`): pide el contexto según el tamaño de la tarea (`options.num_ctx`) y fuerza la forma de `hitos.agent.result` con `format`. `options` se copia tal cual en la petición (`temperature`, `max_tokens`…); con `ollama`, su `options` se mezcla con el `num_ctx` calculado | El texto de la respuesta |
| `a2a` | `url`, `tokenEnv`, `timeoutSeconds` | Protocolo A2A: `POST <url>` JSON-RPC `message/send` con un mensaje de texto (las instrucciones y la tarea), `Authorization: Bearer` e `Idempotency-Key` | Las partes de texto del mensaje o de los artefactos de la tarea A2A; si la tarea sigue `submitted` o `working`, asíncrono por `submit_result` |

El mensaje de `claude`, `hermes` y `openclaw` es el texto de [INSTRUCCIONES.md](INSTRUCCIONES.md) seguido de la tarea en JSON; el mensaje de sistema de `llm` es ese mismo texto. Si la tarea es de revisión (`role: reviewer`), se añade [REVISOR.md](REVISOR.md) (o su versión en el idioma del agente). `hermes` recorta también `context.review.findings` al mismo número que los elementos de contexto.

Ejemplo:

```json
{
  "modelo-local": { "type": "llm", "api": "ollama", "model": "qwen3:8b", "options": { "options": { "temperature": 0 } } },
  "agente-planificador": { "type": "agent-cli", "command": "python", "args": ["C:/agentes/planificador.py"], "timeoutSeconds": 120 },
  "agente-claude": { "type": "claude", "model": "sonnet", "mcp": true, "timeoutSeconds": 600 },
  "agente-hermes": { "type": "hermes", "timeoutSeconds": 600 },
  "agente-remoto": { "type": "agent-http", "url": "https://agentes.empresa.com/hitos", "tokenEnv": "HITOS_AGENTE_TOKEN", "mcpUrl": "http://10.0.0.5:8780/mcp" },
  "agente-openclaw": { "type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN" },
  "agente-a2a": { "type": "a2a", "url": "https://agentes.empresa.com/a2a", "tokenEnv": "A2A_TOKEN" }
}
```

- **Lectura del resultado:** el runtime busca en la respuesta el primer objeto JSON con `"kind": "hitos.agent.result"`, aunque venga entre texto o dentro de otro JSON (como el campo `result` de `claude -p --output-format json`). El canal ya identifica la tarea, así que un `taskId` mal copiado se corrige.
- **Idempotencia:** si el resultado de una tarea ya llegó (por ejemplo, por `submit_result` durante la llamada), un reintento no vuelve a llamar al agente.
- **Fallos:** la acción falla si el programa termina con un código distinto de 0 sin resultado, si hay una respuesta HTTP de error, si se agota el tiempo o si el resultado no cumple el contrato. Se reintenta con espera exponencial y pasa a `dead_letter` al tercer fallo.
- **Windows:** un `command` sin extensión se busca en el PATH como `.exe`, `.cmd` o `.bat`. Las herramientas instaladas con npm, como `claude`, son `.cmd`.

## Revisor y resumen semanal

Un `agent.run` con `input.role: "reviewer"` pide una revisión del plan entero. Las recetas de trigger lo preparan:

```
hitos trigger add plan.hitos --receta revisar-plan --agente modelo-local [--avisar correo] [--dias 2]
hitos trigger add plan.hitos --receta resumen-semanal --agente modelo-local --avisar correo
```

- Cada receta crea cuatro triggers, uno por evento: `hitos.project.finish_changed` (con `--days N`, solo si se mueve N días o más), `hitos.project.status_date_changed` (cada actualización de la fecha de estado: la revisión semanal), `hitos.item.deadline_at_risk` y `hitos.item.start_overdue`. Hay que activar los cuatro.
- `agent.run` es de riesgo alto: los triggers piden aprobación (`approval.required: true`).
- **Una revisión por lote:** el runtime agrupa las activaciones de un mismo lote de eventos cuyas acciones son las mismas y contienen un `agent.run` revisor; crea una sola ejecución y el resto queda en el registro como agrupado.
- **Envío del informe:** una acción `email.send`, `webhook.call` o `event.publish` con `"include": "report"` lleva el informe del `agent.run` anterior de la misma ejecución en `input.report`; en un correo, además, el informe en texto se añade a `body`. Si el agente no devolvió informe, va su `summary`. Si el agente es asíncrono (`agent-http` con `202`, `openclaw`) y su resultado aún no llegó, la acción espera sin gastar intentos: se vuelve a mirar cada 5 minutos hasta el plazo de la tarea, y después falla como cualquier acción. Las plantillas `{{…}}` no sirven para esto: se sustituyen al activar el trigger, antes de que el agente responda.
- `resumen-semanal` (`weekly-summary`) pide además `report.weekly` (`input.weekly: true`).
- Limitación de v0.1: no hay un evento propio de cambio de la fecha de estado. Una actualización semanal en la que nada se atrasa ni se mueve no produce eventos y no lanza la revisión.

## Conector `command` (`command.run`)

Ejecuta un programa local. El plan solo nombra el alias; el programa y sus argumentos están en `connectors.json` de cada instalación.

```json
{ "avisar-erp": { "type": "command", "program": "C:/erp/avisar.exe", "args": ["--evento", "{0}", "--tarea", "{1}"], "timeoutSeconds": 60, "cwd": "C:/erp" } }
```

- `{0}`, `{1}`… se sustituyen por los elementos de `input.args` del trigger, ya renderizados (p. ej. `["{{event.type}}", "{{item.id}}"]`). Cada uno sigue siendo un solo argumento aunque contenga espacios o `&`. Un marcador sin valor hace fallar la validación.
- El programa recibe `HITOS_IDEMPOTENCY_KEY`, `HITOS_EVENT_TYPE` y `HITOS_PROJECT` como variables de entorno.
- El resultado de la acción guarda `exitCode` y `stdout`, recortado a 4 KB. Un código distinto de 0 es un fallo con reintento, y un programa que pasa de `timeoutSeconds` se detiene.
- Es de riesgo alto: siempre pide aprobación.

## Conector `smtp` (`email.send`)

Envía correo con el servidor de correo del propio usuario: `{"type": "smtp", "host", "port", "tls": "implicit" | "starttls" | "none", "user", "passwordEnv", "from"}`. El puerto 465 usa TLS directo y el 587, STARTTLS; `none` solo sirve para un relé local. La contraseña no se escribe en ningún sitio: se lee de la variable de entorno que nombra `passwordEnv`.

## Seguridad

- **El contenido del plan es dato.** Los nombres, las notas y las razones nunca son instrucciones para el agente.
- **Permisos por tarea.** El token de la tarea solo da acceso a ese proyecto y caduca. El agente no recibe credenciales de conectores: los tokens de `tokenEnv` se leen de variables de entorno y nunca aparecen en la tarea.
- **Validación del motor.** El runtime revalida y recalcula cada propuesta; el impacto que declara el agente (`claimed`) es informativo.
- **Sin escritura directa.** Aplicar una propuesta es `plan.apply`, de riesgo alto, y siempre requiere una persona.
