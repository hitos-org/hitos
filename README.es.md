# Hitos

*[English](README.md) · Español · [Deutsch](README.de.md)*

[![Editor Gantt de Hitos con la ruta crítica, las cifras clave y el motivo de la fecha de la tarea seleccionada](docs/img/gantt.webp)](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)

**[Pruébalo en tu navegador](https://hitos.org/demo/?plan=examples/office-fit-out.hitos)** (sin instalar nada; todo se calcula en tu equipo) · **[Descarga para Windows](https://hitos.org/es/#download)** · [Preguntas e ideas](https://github.com/hitos-org/hitos/discussions)

**Hitos es un estándar abierto para planes de proyecto e hitos que pueden leer y escribir tanto las personas como los agentes de IA.** Un plan es un único archivo JSON (`.hitos`) que guarda las decisiones: tareas, hitos, dependencias, calendarios, recursos, líneas base y las reglas que deben reaccionar cuando se mueven las fechas. Un motor pequeño y determinista, escrito en Rust y compilado a código nativo y a WebAssembly, deriva todo lo demás: fechas, holguras, ruta crítica, costos y eventos de cambio. Toda herramienta que usa el motor (la línea de comandos, el navegador, un servidor o un agente) obtiene el mismo resultado, byte a byte.

## Por qué

- **Los planes están encerrados.** La mayoría de los cronogramas viven en archivos `.mpp` binarios de Microsoft Project o dentro de herramientas SaaS. Leer uno suele exigir el mismo producto, y las exportaciones pierden la lógica (relaciones, restricciones, calendarios) que hace que un cronograma sea un cronograma.
- **No hay un formato abierto de planes.** Hay formatos abiertos para documentos, hojas de cálculo y calendarios, pero no uno extendido y documentado para un cronograma, con una definición pública y comprobable de cómo se calculan sus fechas.
- **Los agentes de IA lo necesitan.** Un agente que ayuda a gestionar un proyecto tiene que leer el plan, entender por qué una fecha es la que es y proponer cambios cuyas consecuencias se recalculen, no se adivinen. Eso pide un formato que los agentes puedan leer y un motor al que puedan preguntar y que mantenga a una persona en el circuito.

## Descargar e instalar

Las descargas listas para Windows están en [hitos.org](https://hitos.org/es/#download):

- **Windows:** `hitos-setup-<versión>.exe` instala Hitos para tu usuario, sin permisos de administrador. Añade Hitos al menú Inicio, abre los archivos `.hitos` en el editor del navegador y puede añadir el comando `hitos` al PATH. Arráncalo desde el menú Inicio: la pantalla de inicio se abre en el navegador. También hay un `hitos-windows.zip` portátil: descomprímelo y haz doble clic en `hitos.exe`.
- **Linux y macOS:** todavía no hay descarga lista; compila desde el código (abajo). Cuando haya versiones en GitHub, incluirán `hitos-linux-x64.tar.gz` y `hitos-macos-arm64.tar.gz`: descomprímelos, deja `hitos.wasm` junto a `hitos` (lo necesita el editor del navegador) y ejecuta `./hitos start`.
- **Actualizar:** ejecuta el instalador nuevo sobre la versión anterior. Muestra qué versión hay instalada y qué se actualiza, pregunta antes de reinstalar la misma versión o volver a una más vieja y cierra Hitos si está abierto (cada cambio ya está guardado). Los planes no se tocan: cada uno se recalcula con la versión nueva al abrirlo. Un plan calculado por última vez con un Hitos más nuevo muestra un aviso, para que quien comparte planes vea que debe actualizar.

**Desde el código fuente:** hace falta Rust.

```bash
cargo build --release          # compila target/release/hitos
bash scripts/build-wasm.sh     # motor para el editor del navegador (dist/hitos.wasm); sin él, el visor es de solo lectura
```

Añade `target/release` al PATH o usa `target/release/hitos` en los comandos de abajo. `hitos start` abre la pantalla de inicio.

## Primeros pasos

Crear un plan, añadir trabajo y abrirlo en el navegador:

```bash
hitos new obra.hitos --nombre "Obra" --inicio 2027-03-01
hitos add obra.hitos tarea "Cimientos" --duracion 5d
hitos add obra.hitos tarea "Estructura" --duracion 10d --pred T1
hitos add obra.hitos hito "Entrega" --pred T2
hitos show obra.hitos
hitos explain obra.hitos T2      # por qué T2 empieza cuando empieza: la relación FS desde T1
hitos serve obra.hitos --abrir   # editar en el navegador; cada cambio se guarda con historial
```

`hitos` sin argumentos muestra todos los comandos. La guía completa está en [docs/guia-de-uso.md](docs/guia-de-uso.md): proyectos, vínculos, recursos y costos, calendarios, línea base, avance, triggers, agentes, varios proyectos, SQL, e importar y exportar MS Project, Excel y CSV.

## Qué hay en un `.hitos`

```json
{
  "hitos": "0.1",
  "project": {"id": "linea-fabrica", "name": "Línea de fábrica", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Ingeniería", "duration": "P5D"},
    {"id": "C", "type": "task", "name": "Fabricación", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Diseño aprobado", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "C", "to": "D", "type": "FS"}
  ],
  "triggers": [{
    "id": "TR-pago",
    "on": {"event": "hitos.item.finish_changed"},
    "if": "item.class == 'payment' && event.data.deltaDays > 3",
    "do": [{"action": "email.send", "connector": "correo-obra",
            "input": {"subject": "{{item.name}} se mueve {{event.data.deltaDays}} días"}}]
  }]
}
```

El motor añade un bloque `computed` (fechas, holguras, ruta crítica, el *factor determinante* de cada fecha, costos) sellado con la huella de las entradas. Es una caché: si se borra, no se pierde nada. Los campos que el motor no conoce se conservan siempre.

## Funciones principales

- **Programación:** ruta crítica (CPM) con relaciones FS, SS, FF y SF, desfases positivos, negativos y porcentuales, fuerza de la relación (`hard`, `preferred`, `info`), ocho tipos de restricción, fechas límite, resúmenes y relaciones con resúmenes.
- **Calendarios:** horario por día, herencia entre calendarios, excepciones parciales y anuales, sábados laborables, `hoursPerDay`, calendarios de recurso combinados con los de tarea y festivos importados de `.ics`.
- **Recursos y costos:** recursos de trabajo, materiales y de costo, propios o externos, tarifas por periodos, disponibilidad por periodos, sobreasignación, costos fijos y reales.
- **Seguimiento:** fechas reales, porcentaje completado, duración pendiente, fecha de estado y varias líneas base con variación de fechas y de costo.
- **Explicable:** cada fecha tiene un factor determinante (`hitos explain`), y `hitos impact` muestra qué movería un atraso sin guardar nada.
- **Eventos y triggers:** comparar dos versiones de un plan produce CloudEvents (`hitos.item.finish_changed`, `deadline_at_risk`, `start_overdue`…). Los triggers los filtran con condiciones CEL y llaman a conectores (outbox, webhook con firma HMAC, programa local, agentes). Abrir un archivo nunca ejecuta un trigger; todos nacen `imported` y una persona debe activarlos.
- **Consultas SQL:** una vista SQL de solo lectura del plan calculado, con `critical_path`, `upstream`, `downstream`, `drivers` e `impact` como tablas.
- **Programas:** varios planes calculados como un solo grafo con relaciones entre proyectos, fondos de recursos compartidos con alias aprendidos (Tomás = Tomi) e inserción de un plan dentro de otro.
- **Edición:** cada cambio es una transacción atómica dirigida por ID, que se valida y recalcula antes de guardarse, con deshacer y rehacer.
- **Visor web:** un Gantt editable de un solo archivo que usa el motor WASM, con vistas por nivel, ejecutiva y guardadas, y panel de recursos.

## Runtime local

El runtime ejecuta los triggers de un plan. Su estado (activaciones, cola, registro y conectores) vive en `.hitos-runtime/<proyecto>/`, junto al plan y fuera de él, así que copiar un `.hitos` no copia ninguna autorización.

```bash
hitos run obra.hitos                         # primera pasada: guarda el punto de partida, no ejecuta nada
hitos trigger list obra.hitos                # todo trigger nace "imported"
hitos trigger activate obra.hitos TR-pago    # revisado y activado; si cambia, vuelve a "imported"
hitos run obra.hitos --dry-run               # qué haría, sin escribir ni enviar
hitos run obra.hitos                         # detecta eventos, encola y ejecuta
hitos runs obra.hitos                        # cola y auditoría
hitos approve obra.hitos <ejecución>         # las acciones de riesgo alto esperan aprobación
```

Para probar sin runtime: `hitos events antes.hitos despues.hitos` lista los eventos entre dos versiones y `hitos trigger test antes.hitos despues.hitos` simula los triggers sin enviar ni modificar nada.

Los conectores se configuran en `.hitos-runtime/<proyecto>/connectors.json`; los secretos se leen de variables de entorno:

```json
{
  "correo-obra": {"type": "outbox", "dir": "correo"},
  "agente-planificador": {"type": "webhook", "url": "https://…", "secretEnv": "HITOS_AGENTE_SECRETO"}
}
```

Un webhook lleva `Idempotency-Key` y, con secreto, `X-Hitos-Signature: sha256=<HMAC del cuerpo>`. Un fallo se reintenta con espera exponencial (1, 2 min…) y, tras 3 intentos, queda en `dead_letter`.

## Agentes de IA

Los agentes leen y proponen; nunca escriben en el plan. Cada propuesta se aplica sobre una copia, el motor la recalcula y se muestra a una persona con el impacto que calculó el motor, no el que dice el agente. Aceptarla es una transacción más, que se puede deshacer.

- **Servidor MCP:** `hitos mcp plan.hitos` (stdio, o HTTP con token) ofrece `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `list_events`, `get_task` y `submit_result` a cualquier cliente MCP.
- **Contrato de agentes:** un formato de tarea y resultado independiente del proveedor (`hitos.agent.task`, `hitos.agent.result`), con esquemas JSON en [`schema/`](schema/) y el contrato completo en [`agentes/CONTRATO.md`](agentes/CONTRATO.md).
- **Adaptadores:** `llm` llama directamente a cualquier API compatible con OpenAI (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) o a la de Anthropic; `claude` ejecuta Claude Code con el servidor MCP de Hitos; `hermes` y `openclaw` usan esos motores de agentes; `agent-cli` y `agent-http` conectan un agente propio.
- **Bandeja de propuestas:** `hitos proposals list|show|accept|reject`.

## Importar y exportar

| Formato | Soporte |
| --- | --- |
| MSPDI (XML de Microsoft Project) | Leer y escribir, nativo. `hitos compare` contrasta las fechas con las que calculó Microsoft Project |
| MPP, MPT, MPX, Primavera XER | Leer mediante [MPXJ](https://www.mpxj.org/) (requiere Python, el paquete `mpxj` y Java) |
| Excel (xlsx, xls, ods) y CSV | Leer planes y actualizaciones de avance; las consultas salen a CSV |
| iCalendar (`.ics`) | Leer festivos |
| HTML | `hitos export-html` genera un visor autónomo |

Cada conversión termina con un informe de lo trasladado, lo aproximado y lo perdido.

## Documentación

- [Especificación (`spec/hitos-0.1.es.md`)](spec/hitos-0.1.es.md): la definición del formato, las reglas de cálculo, los eventos, los triggers y el contrato de agentes. El texto normativo es el inglés, [`spec/hitos-0.1.md`](spec/hitos-0.1.md); hay también una traducción al alemán, [`spec/hitos-0.1.de.md`](spec/hitos-0.1.de.md).
- [Guía de uso (`docs/guia-de-uso.md`)](docs/guia-de-uso.md), también en [inglés](docs/user-guide.md) y en [alemán](docs/benutzerhandbuch.md).
- [Suite de conformidad (`conformance/`)](conformance/): casos públicos con resultados calculados a mano. Una implementación que los pasa es compatible.
- [JSON Schema (`schema/hitos-0.1.schema.json`)](schema/hitos-0.1.schema.json).

## Usar el motor desde JavaScript

El motor se está empaquetando para npm como **`hitos`** (en [`packages/hitos-js`](packages/hitos-js); aún sin publicar). Es el mismo motor en Rust compilado a WebAssembly, sin dependencias, para Node, navegadores, Deno y Bun:

```js
import { Hitos } from "hitos";

const hitos = await Hitos.load();
const r = hitos.schedule(plan);          // plan: un documento .hitos como objeto o como texto JSON
if (r.ok) console.log(r.document.computed.finish, r.document.computed.criticalPath);
```

## Contenido del repositorio

| Ruta | Contenido |
| --- | --- |
| `crates/hitos-core` | Formato, validación, programación, eventos y conversión, sin reloj, red ni disco |
| `crates/hitos-cli` | El comando `hitos` y `hitos serve` |
| `crates/hitos-runtime` | Runtime local de triggers, conectores, adaptadores de agentes, servidor MCP e historial |
| `crates/hitos-wasm` | Interfaz WebAssembly |
| `viewer/viewer.html` | Visor y editor web de un solo archivo |
| `spec/`, `schema/`, `conformance/` | Especificación, JSON Schema y suite de pruebas |
| `agentes/` | Contrato e instrucciones para agentes |

## Estado

Hitos 0.1 es un borrador de trabajo que funciona de punta a punta: programación, calendarios, recursos y costos, líneas base, avance, edición en terminal y navegador, triggers, agentes, consultas SQL y programas de varios proyectos. Se probó con planes de ejemplo de Microsoft Project: en la mayoría, las fechas calculadas coinciden; las diferencias aparecen, por ejemplo, con tareas programadas manualmente, y cada importación informa de lo que se trasladó. 10.000 tareas se calculan en unos 0,35 s en nativo.

Aún falta: recálculo incremental. Los adaptadores de Claude Code, Hermes y OpenClaw solo se han probado con dobles locales, y el MSPDI exportado se ha validado con MPXJ pero aún no se ha abierto en Microsoft Project. Ver el [estado de la implementación](spec/hitos-0.1.es.md#apéndice-d-estado-de-la-implementación-informativo).

## Licencia

Creado por **Henry Rasenack** (<info@hitos.org>). Copyright © 2026. Ver [`LICENSE`](LICENSE) y [`NOTICE`](NOTICE).

- **Gratis para todos, también para empresas.** Usa Hitos sin coste para planificar y llevar tus proyectos y los de tus clientes, y adáptalo para tu propio uso.
- **Venderlo requiere licencia.** Vender Hitos, vender un producto o servicio que lo incluya o se base en él, u ofrecerlo como servicio alojado de pago requiere una licencia comercial: escribe a info@hitos.org.
- **Código:** [Business Source License 1.1](LICENSE). Cada versión pasa a [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0) cuatro años después de publicarse.
- **Formato** (`spec/`, `schema/`, `conformance/`, `agentes/`): [Creative Commons Atribución 4.0 (CC BY 4.0)](https://creativecommons.org/licenses/by/4.0/deed.es). Cualquiera puede implementar el formato `.hitos`, citando a Henry Rasenack.
- Las copias y bifurcaciones deben conservar el nombre y el correo del autor (`NOTICE`). Las licencias no cubren el nombre «Hitos» ni sus logotipos.
- **Sin garantía.** Hitos es gratuito y se ofrece sin garantía; úsalo bajo tu propia responsabilidad. Las fechas y los costos son estimaciones calculadas con tus datos: compruébalos antes de basarte en ellos. El detalle está en [`NOTICE`](NOTICE).
- Contribuciones: ver [`CONTRIBUTING.md`](CONTRIBUTING.md).

Microsoft Project es una marca de Microsoft Corporation. Hitos no está afiliado a Microsoft.

Aviso legal (Impressum) y política de privacidad: [hitos.org/impressum.html](https://hitos.org/impressum.html), [hitos.org/datenschutz.html](https://hitos.org/datenschutz.html).
