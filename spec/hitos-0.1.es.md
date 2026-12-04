# Hitos 0.1: especificación del formato y del motor

*[English](hitos-0.1.md) · Español · [Deutsch](hitos-0.1.de.md)*

| | |
| --- | --- |
| **Versión** | 0.1 (borrador) |
| **Fecha** | 2026-11-04 |
| **Estado** | Borrador de trabajo. Antes de la 1.0 aún puede haber cambios incompatibles (ver §3.3). |
| **Texto normativo** | El inglés: [`hitos-0.1.md`](hitos-0.1.md). Esta es una traducción que se mantiene sincronizada, con las mismas secciones; si difieren, manda el texto en inglés. Hay también una traducción al alemán: [`hitos-0.1.de.md`](hitos-0.1.de.md). |
| **Esquema** | [`schema/hitos-0.1.schema.json`](../schema/hitos-0.1.schema.json) (JSON Schema 2020-12) |
| **Suite de pruebas** | [`conformance/`](../conformance/) |
| **Autor** | Henry Rasenack. Copyright © 2026. |
| **Licencia** | El texto de esta especificación se publica bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/deed.es). |

## Resumen

Hitos es un formato de archivo abierto (`.hitos`) para planes de proyecto con hitos, relaciones ricas y triggers, junto con las reglas que un motor usa para calcularlos. Un `.hitos` es un único documento JSON que guarda las decisiones del plan (tareas, relaciones, calendarios, recursos, líneas base, reglas); las fechas, holguras, ruta crítica, costos y eventos se derivan de él de forma determinista, así que cualquier motor conforme (web, línea de comandos, escritorio o servidor) calcula exactamente lo mismo. El formato está pensado para que lo lean y escriban personas, programas y agentes de IA.

## Contenido

1. [Introducción](#1-introducción)
2. [Arquitectura (informativa)](#2-arquitectura-informativa)
3. [Formato del documento](#3-formato-del-documento)
4. [Referencia de campos](#4-referencia-de-campos)
5. [Archivos relacionados](#5-archivos-relacionados)
6. [Validación y diagnósticos](#6-validación-y-diagnósticos)
7. [Programación](#7-programación)
8. [Transacciones](#8-transacciones)
9. [Eventos](#9-eventos)
10. [Triggers y conectores](#10-triggers-y-conectores)
11. [Contrato de agentes](#11-contrato-de-agentes)
12. [Consultas](#12-consultas)
13. [Conversión](#13-conversión)
14. [Conformidad](#14-conformidad)
15. [Consideraciones de seguridad](#15-consideraciones-de-seguridad)
16. [Consideraciones de privacidad](#16-consideraciones-de-privacidad)
17. [Tipo de medio y extensiones](#17-tipo-de-medio-y-extensiones)
18. [Referencias](#18-referencias)
- [Apéndice A. Ejemplo completo (informativo)](#apéndice-a-ejemplo-completo-informativo)
- [Apéndice B. Línea de comandos (informativo)](#apéndice-b-línea-de-comandos-informativo)
- [Apéndice C. Runtime local (informativo)](#apéndice-c-runtime-local-informativo)
- [Apéndice D. Estado de la implementación (informativo)](#apéndice-d-estado-de-la-implementación-informativo)
- [Apéndice E. Cuestiones abiertas (informativo)](#apéndice-e-cuestiones-abiertas-informativo)

---

## 1. Introducción

### 1.1 Alcance

La versión 0.1 cubre: un proyecto por archivo; programación por ruta crítica (CPM); calendarios con herencia y excepciones; restricciones y fechas límite; recursos, asignaciones y costos; líneas base; seguimiento del avance; eventos derivados de los cambios del plan; triggers; un contrato de agentes; programas de varios proyectos y fondos de recursos compartidos; y conversión desde y hacia Microsoft Project (MSPDI).

Fuera de la 0.1, con espacio reservado en el modelo: Monte Carlo, edición simultánea en tiempo real y un almacén multiusuario en base de datos.

### 1.2 Convenciones

Las palabras clave **MUST** (debe), **MUST NOT** (no debe), **REQUIRED**, **SHALL**, **SHALL NOT**, **SHOULD** (debería), **SHOULD NOT**, **RECOMMENDED**, **MAY** (puede) y **OPTIONAL** se interpretan según BCP 14 ([RFC 2119], [RFC 8174]) cuando aparecen en mayúsculas. En esta traducción se escriben como **DEBE**, **NO DEBE**, **DEBERÍA**, **NO DEBERÍA** y **PUEDE**, con el mismo valor que en el texto inglés.

Las secciones y apéndices marcados *(informativo)* no contienen requisitos. Todo lo demás es normativo. Los ejemplos son informativos salvo que se diga lo contrario.

En las fórmulas, `p` es la predecesora de una relación, `s` la sucesora y `lag` el desfase; `ES`, `EF`, `LS` y `LF` son inicio temprano, fin temprano, inicio tardío y fin tardío.

### 1.3 Principios de diseño (normativos)

Una implementación conforme **DEBE** respetar estos principios; las secciones siguientes los precisan.

1. **Determinismo.** Las mismas entradas, opciones y versión del motor **DEBEN** producir el mismo bloque `computed`, byte a byte.
2. **Separación.** Las entradas son la fuente de verdad. `computed` es una caché descartable; borrarla **NO DEBE** perder información.
3. **Abrir no ejecuta.** Leer, validar, calcular o mostrar un archivo **NO DEBE** disparar acciones, red ni ejecución de código.
4. **Sin secretos.** El archivo guarda alias de conexión, nunca credenciales.
5. **Sin pérdida silenciosa.** Un motor **DEBE** conservar los campos que no entiende, y toda conversión **DEBE** informar lo que no pudo trasladar.
6. **Explicabilidad.** Cada fecha calculada **DEBE** poder rastrearse hasta la relación, restricción, calendario, dato real o fecha de estado que la determinó (su *factor determinante*).
7. **Núcleo sin efectos.** El cálculo **NO DEBE** leer el reloj, la red ni el disco. La fecha de estado y cualquier otro dato externo entran como datos.

### 1.4 Terminología

- **Elemento:** una tarea, hito o resumen de `items`.
- **Hoja:** una tarea o un hito (un elemento que no es resumen).
- **Minuto laborable:** un minuto dentro de un tramo laborable del calendario aplicable.
- **Motor:** una implementación de las reglas de cálculo de este documento.
- **Runtime:** el componente que ejecuta triggers y guarda activaciones, credenciales y el registro de ejecuciones. No forma parte del archivo.

## 2. Arquitectura (informativa)

Hitos es un solo núcleo, escrito una vez y compilado para cada plataforma, que coordina siete motores. Las interfaces nunca implementan reglas de programación; se las piden al núcleo.

```mermaid
flowchart TB
  UI["Interfaces: CLI · visor web (WASM) · escritorio · servidor · MCP"] --> CORE["Núcleo (hitos-core)"]
  CORE --> V["Validación"]
  CORE --> S["Programación"]
  CORE --> Q["Consultas"]
  CORE --> T["Triggers"]
  CORE --> C["Conversión"]
  CORE --> P["Persistencia"]
  CORE --> W["Vistas"]
  T -. "conectores (runtime)" .-> EXT["Exterior: webhooks, agentes, programas"]
  C -. "archivos" .-> FMT["MSPDI, MPP vía MPXJ, Excel, CSV, iCalendar"]
  P -. "disco / base de datos" .-> STORE["archivos .hitos, historial"]
```

- **Validación, programación y consultas** son puras: sin reloj, red ni disco.
- **Triggers, conversión y persistencia** son los únicos motores que tocan el exterior, y solo a través del runtime o del programa anfitrión, nunca al abrir un archivo.
- **Vistas** convierte datos en una estructura de presentación y deja el dibujo a la interfaz.

## 3. Formato del documento

### 3.1 Codificación

Un `.hitos` **DEBE** ser un único texto JSON ([RFC 8259]) en UTF-8 cuyo valor raíz sea un objeto. Las implementaciones **DEBERÍAN** escribirlo sin BOM.

### 3.2 Estructura

| Miembro | Obligatorio | Tipo | Contenido |
| --- | --- | --- | --- |
| `hitos` | sí | entrada | Versión del formato (§3.3) |
| `project` | sí | entrada | Identidad, inicio, calendario, fecha de estado, línea base activa, moneda (§4.2) |
| `calendars` | no | entrada | Tiempo laborable (§4.3) |
| `items` | sí | entrada | Tareas, hitos y resúmenes (§4.4) |
| `links` | no | entrada | Relaciones de dependencia (§4.5) |
| `resources` | no | entrada | Personas, equipos, materiales y recursos de costo (§4.6) |
| `assignments` | no | entrada | Recursos asignados a tareas (§4.7) |
| `baselines` | no | entrada | Fechas y costos congelados (§4.8) |
| `triggers` | no | entrada | Reglas que reaccionan a eventos (§4.9) |
| `views` | no | entrada | Vistas guardadas (§4.10) |
| `extensions` | no | entrada | Datos de terceros con espacio de nombres (§4.11) |
| `subprojects` | no | entrada | Solo en un programa (§5.1) |
| `computed` | no | caché | Resultado del último cálculo (§4.12) |

### 3.3 Versiones y campos desconocidos

- `hitos` **DEBE** ser una cadena `"MAYOR.MENOR"`. Este documento define `"0.1"`.
- El formato sigue versionado semántico: una versión menor solo añade miembros opcionales y reglas que no cambian el resultado de documentos válidos en la versión menor anterior; una versión mayor puede romper la compatibilidad. Mientras MAYOR sea `0`, una versión menor **PUEDE** incluir cambios incompatibles, que su especificación **DEBE** enumerar.
- Un motor que no admite la versión mayor de un documento **NO DEBERÍA** calcularlo y **PUEDE** abrirlo en solo lectura (`HIT-E002`). Un documento con una versión menor más nueva que la que admite el motor se calcula con el aviso `HIT-Q001`: puede usar miembros o reglas que el motor no conoce.
- `computed.engine` nombra el motor que escribió la caché. Una caché escrita por otro motor u otra versión **DEBE** tratarse como desactualizada y recalcularse antes de usarla para editar; una interfaz **DEBERÍA** avisar cuando ese motor es más nuevo que el suyo, porque quienes comparten el plan pueden ver cifras distintas.
- Las implementaciones **DEBEN** conservar los miembros que no entienden (en cualquier nivel, también dentro de elementos, recursos y triggers) al leer y escribir un documento, y **NO DEBEN** reordenar arrays cuyo orden tiene significado (`items`, `links`, `calendars[].exceptions`, `resources[].availability`). El orden de los miembros dentro de los objetos **DEBERÍA** conservarse.
- Los miembros nuevos definidos por terceros **DEBERÍAN** ir en `extensions` (§4.11) y no en la raíz.

### 3.4 Tiempo, cantidades e identidad

- **Instantes:** hora local del proyecto, `YYYY-MM-DD` o `YYYY-MM-DDTHH:MM`, sin segundos ni desfase horario. `project.timezone`, si existe, es un nombre de zona IANA que indica a los consumidores cómo situar el plan en una línea de tiempo global; el cálculo no convierte zonas horarias.
- **Fechas sin hora:** valen el comienzo del día (00:00) en campos de inicio (`project.start`, `actualStart`, fechas de `SNET`/`SNLT`/`MSO`, `baselines[].items[].start`, `from` de disponibilidad y tarifas) y el final del día (24:00) en campos de fin (`deadline`, `actualFinish`, fechas de `FNET`/`FNLT`/`MFO`, `baselines[].items[].finish`).
- **Duraciones:** duraciones de tiempo laborable al estilo ISO 8601 con la gramática `-?P(nD)?(T(nH)?(nM)?)?` y `n` entero (por ejemplo `P5D`, `PT4H`, `P1DT2H30M`). No se admiten `W`, `Y`, meses, segundos ni decimales. `P1D` equivale a las `hoursPerDay` del calendario aplicable (§4.3). El signo negativo solo tiene sentido en desfases.
- **Aritmética interna:** **DEBE** usar minutos laborables enteros. El dinero **DEBE** tratarse en céntimos enteros (redondeo al céntimo más cercano, mitades lejos de cero) y las unidades de recurso en milésimas enteras (`1` = `100%` = 1000). Los motores **NO DEBEN** usar coma flotante en la aritmética de fechas.
- **Unidades:** un número (`1` = una unidad a jornada completa, `0.5` = media) o un porcentaje en texto (`"50%"`).
- **IDs:** cadenas no vacías, únicas en su colección, permanentes y nunca reutilizadas. El número de fila no es un identificador. Una edición **NO DEBE** cambiar un ID (§8).

### 3.5 Huella de entradas y caché `computed`

- `computed.inputHash` es `"sha256:"` seguido del SHA-256 en hexadecimal en minúsculas de la serialización canónica del documento completo **sin** su miembro `computed`.
- La serialización canónica sigue el JSON Canonicalization Scheme ([RFC 8785]): sin espacios innecesarios, miembros ordenados por las unidades UTF-16 de sus nombres y números en su forma más corta, así que `40.0` y `40` dan la misma huella.
- Un consumidor **DEBE** ignorar (tratar como ausente) un `computed` cuyo `inputHash` no coincida con el documento, y **DEBERÍA** recalcularlo o mostrarlo como desactualizado.
- `computed` **NO DEBE** usarse como entrada de ningún cálculo.

## 4. Referencia de campos

Salvo que se indique otra cosa, todos los miembros son opcionales. Los valores por defecto van entre paréntesis.

### 4.1 `hitos`

Cadena; la versión del formato, `"0.1"`.

### 4.2 `project`

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | Identificador del proyecto; se usa en el `source` de los eventos (§9). **DEBERÍA** ser único globalmente (por ejemplo, un UUID). |
| `name` | cadena | Nombre visible. |
| `start` | instante | **Obligatorio.** Ninguna tarea empieza antes del primer minuto laborable en ese instante o después. |
| `calendar` | cadena | Calendario del proyecto (`"standard"`). |
| `statusDate` | instante | Fecha de estado para el avance (§7.7) y los eventos de tiempo (§9). |
| `timezone` | cadena | Zona IANA; informativa para los consumidores (§3.4). |
| `currency` | cadena | Código ISO 4217 de todos los importes del archivo. |
| `baseline` | cadena | ID de la línea base activa (§4.8). Inexistente: `HIT-R005`. |
| `review` | objeto | Umbrales de la revisión del plan (§6.2): `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`. |

### 4.3 `calendars`

Un calendario define cuándo se trabaja. El proyecto, cada elemento y cada recurso **PUEDEN** usar uno distinto. El calendario `standard` siempre existe: lunes a viernes, `08:00-12:00` y `13:00-17:00`; un documento **PUEDE** redefinirlo.

```json
{
  "id": "ana", "name": "Ana",
  "base": "oficina",
  "workdays": [1, 2, 3, 4, 5],
  "shifts": ["08:00-12:00", "13:00-17:00"],
  "week": {"5": ["08:00-14:00"], "6": []},
  "hoursPerDay": 8,
  "exceptions": [
    {"name": "San José", "date": "2027-03-19"},
    {"name": "Nochebuena", "every": "year", "date": "12-24", "shifts": ["08:00-12:00"]},
    {"name": "Vacaciones", "from": "2027-08-02", "to": "2027-08-13"}
  ]
}
```

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio.** Sin él: `HIT-E011`. |
| `name` | cadena | Nombre visible. |
| `workdays` | enteros | Días laborables, `1` = lunes … `7` = domingo (`[1,2,3,4,5]`). |
| `shifts` | cadenas | Tramos `"HH:MM-HH:MM"` de cada día laborable, ascendentes y sin solaparse, fin ≤ `24:00` (`["08:00-12:00","13:00-17:00"]`). Inválido: `HIT-E012`. |
| `week` | objeto | Horario propio de un día de la semana, claves `"1"`…`"7"`; `[]` lo hace no laborable. Se aplica después de `workdays`/`shifts`. |
| `hoursPerDay` | número | Horas de `P1D`, `0 < h ≤ 24`. Por defecto, la jornada más larga de la semana resuelta. |
| `exceptions` | objetos | Un día (`date`: `YYYY-MM-DD`), un rango (`from`, `to`, como mucho ~10 años) o cada año (`every: "year"`, `date: "MM-DD"`). Sin `shifts` el día es no laborable; con `shifts` tiene ese horario, que también puede hacer laborable un día libre (un sábado). Una excepción con fecha manda sobre una anual del mismo día. |
| `holidays` | instantes | Forma abreviada de excepciones no laborables de un día. |
| `base` | cadena | Hereda semana, `workdays`, `shifts`, `hoursPerDay` y excepciones de otro calendario (§7.3). Base inexistente o circular: `HIT-E014`. |

Un calendario cuya semana y excepciones resueltas no tienen tiempo laborable es inválido (`HIT-E013`).

### 4.4 `items`

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio**, único (`HIT-E006`, `HIT-R002`). |
| `type` | `"task"`, `"milestone"`, `"summary"` | **Obligatorio** (`HIT-E007`). |
| `name` | cadena | Nombre visible. |
| `parent` | cadena | ID de un resumen (`HIT-R003` si no existe, `HIT-G002` si no es resumen o la jerarquía es circular). El orden de `items` es el orden del esquema. |
| `duration` | duración | **Obligatoria en tareas** (`HIT-E008`); se ignora en hitos y resúmenes. Se admite `P0D`. |
| `calendar` | cadena | Calendario del elemento (el del proyecto). Inexistente: `HIT-R001`. |
| `constraint` | objeto | `{"type": ASAP\|ALAP\|SNET\|SNLT\|FNET\|FNLT\|MSO\|MFO, "date": instante}`; `date` es obligatoria salvo en ASAP/ALAP (`HIT-E017`). |
| `deadline` | instante | Fecha límite; nunca mueve el elemento (§7.6). |
| `actualStart`, `actualFinish` | instante | Fechas reales; `actualFinish` requiere `actualStart` (`HIT-E010`). |
| `percentComplete` | entero 0–100 | Porcentaje completado por duración (`HIT-E010` fuera de rango). |
| `remainingDuration` | duración | Trabajo pendiente reestimado (`HIT-E019`). |
| `levelingDelay` | duración | Retraso por redistribución de recursos, en tiempo transcurrido: `D` son 24 horas (§7.13, `HIT-E022`). Lo escribe la redistribución. |
| `fixedCost` | número | Costo fijo en la moneda del proyecto. |
| `fixedCostAccrual` | `start`, `prorated`, `end` | Cuándo cuenta el costo fijo en el tiempo (`prorated`) (§7.9.1, `HIT-E030`). |
| `actualCost` | número | Costo real declarado: lo ya gastado; el costo del elemento es esto más el costo restante (§7.9). |
| `useResourceCalendars` | booleano | Programar con los calendarios de sus recursos de trabajo (`true`). |
| `class` | cadena | Clasificación libre para consultas y triggers (por ejemplo `"payment"`). |
| `color` | cadena | Color de la barra del elemento, `#rrggbb`. Solo presentación: nunca afecta al cálculo; los visores **PUEDEN** ignorarlo. |
| `responsible` | cadena | ID del recurso que responde por el elemento (§7.14); en un resumen, también por los elementos que contiene sin responsable propio. No hace falta que esté asignado. Recurso inexistente: `HIT-R003`; si no es una cadena: `HIT-E023`. |
| `blocked` | booleano o cadena | El elemento no puede avanzar por un motivo que el plan no muestra; una cadena es el motivo (`"Falta el permiso"`). Nunca mueve fechas (§7.14). Otros valores: `HIT-E023`. |
| `notes` | cadena | Texto libre. Dato no confiable para los agentes (§15). |

Los resúmenes **PUEDEN** tener asignaciones: trabajan todo el lapso del resumen (§7.9), como un supervisor en una fase. Su `duration` y `constraint` no tienen efecto en la 0.1.

### 4.5 `links`

| Campo | Tipo | Regla |
| --- | --- | --- |
| `from`, `to` | cadena | **Obligatorios.** IDs de elementos (`HIT-R003`). `from` = `to` es un ciclo (`HIT-G001`). |
| `type` | `FS`, `SS`, `FF`, `SF` | (`FS`). Otro valor: `HIT-E014`. |
| `lag` | duración o `"n%"` | (`P0D`). Puede ser negativo. `n%` es un porcentaje de la duración de la predecesora (`HIT-E015`). |
| `lagCalendar` | cadena | Calendario con el que se cuenta el desfase (el de la sucesora). |
| `strength` | `hard`, `preferred`, `info` | (`hard`) (`HIT-E016`), §7.4. |
| `reason` | cadena | Motivo de la relación. |

Una relación se identifica por su par `(from, to)`; **DEBERÍA** haber como mucho una por par.

### 4.6 `resources`

```json
"resources": [{
  "id": "ana", "name": "Ana López", "type": "work", "kind": "internal",
  "email": "ana@example.com", "calendar": "ana", "maxUnits": 1,
  "availability": [{"from": "2027-03-15", "to": "2027-04-30", "units": "50%"}],
  "rates": [{"hour": 40, "perUse": 10}, {"from": "2027-07-01", "hour": 44}]
}]
```

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio**, único (`HIT-E030`, `HIT-R002`). |
| `name` | cadena | Nombre visible (el ID). |
| `type` | `work`, `material`, `cost` | (`work`) (`HIT-E030`). |
| `kind` | `internal`, `external` | Propio o de terceros (`internal`) (`HIT-E030`). |
| `calendar` | cadena | Calendario del recurso (el del proyecto para la carga; §7.3 para programar). |
| `maxUnits` | unidades | Capacidad, `1` = una persona a jornada completa (`1`). **DEBE** ser positiva (`HIT-E031`). |
| `availability` | objetos | Periodos `{from?, to?, units}` (fechas, `from ≤ to`, `units ≥ 0`; `HIT-E031`). Un día dado vale el **último** periodo de la lista que lo contiene; fuera de todos, `maxUnits`. |
| `rates` | objetos | `{from?, hour, overtime, perUse, perUnit}`: tarifa por hora, tarifa por hora extra, costo por uso y costo por unidad de material. Cada tarifa vale desde su `from` (la primera, desde siempre) (`HIT-E032`). |
| `accrue` | `start`, `prorated`, `end` | Cuándo cuenta el costo del recurso en el tiempo (`prorated`) (§7.9.1, `HIT-E030`). |
| `unit` | cadena | Unidad de medida de un material (`"m3"`). |
| `email`, `company`, `group`, `code` | cadena | Datos de contacto y de emparejamiento (§5.2, §16). |
| `aliases` | cadenas | Nombres alternativos aprendidos al emparejar recursos (§5.2). |

### 4.7 `assignments`

| Campo | Tipo | Regla |
| --- | --- | --- |
| `task` | cadena | **Obligatorio.** ID de una tarea, hito o resumen (`HIT-R003`). |
| `resource` | cadena | **Obligatorio.** ID del recurso (`HIT-R003`). El par `(task, resource)` es único (`HIT-R002`). |
| `units` | unidades | Recursos de trabajo: dedicación (`1`); **DEBE** ser positiva (`HIT-E033`). |
| `quantity` | número | Materiales: cantidad en la `unit` del recurso. |
| `amount` | número | Recursos de costo: importe. |
| `overtimeWork` | número | Recursos de trabajo: horas del trabajo de la asignación que se pagan con la tarifa `overtime`. No cambia fechas ni trabajo. No negativo (`HIT-E033`). |
| `actualWork` | número | Recursos de trabajo: horas trabajadas de verdad (§7.9). No negativo (`HIT-E033`). |

### 4.8 `baselines`

Una línea base guarda solo las fechas y el costo de cada elemento, no una copia del plan. **PUEDEN** coexistir varias; `project.baseline` indica la activa.

```json
"baselines": [{"id": "BL0", "name": "Contrato", "statusDate": "2013-10-01T08:00", "items": {
  "T18": {"start": "2013-10-04T08:00", "finish": "2013-10-22T17:00", "duration": "P13D", "cost": 5200, "workHours": 104}}}]
```

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio**, único (`HIT-E020`, `HIT-R002`). |
| `name` | cadena | Nombre visible. |
| `statusDate` | instante | Fecha de estado al congelarla. |
| `items` | objeto | ID del elemento → `{start, finish, duration?, cost?, ownCost?, workHours?}`. `start` y `finish` son obligatorios (`HIT-E020`). `ownCost`: en un resumen con asignaciones propias, el costo de esas asignaciones (§7.9, §7.12). Un elemento ausente no tiene variación, y no es un error. |

### 4.9 `triggers`

```json
{
  "id": "TR-hito-de-pago",
  "name": "Un hito de pago se mueve más de 3 días",
  "on": {"event": "hitos.item.finish_changed", "target": "D"},
  "if": "item.class == 'payment' && event.data.deltaDays > 3",
  "do": [
    {"action": "email.send", "connector": "correo-obra",
     "input": {"subject": "{{item.name}} se mueve {{event.data.deltaDays}} días"}}
  ],
  "approval": {"required": false}
}
```

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio.** |
| `name` | cadena | Nombre visible. |
| `on.event` | cadena | Un tipo de evento de §9.2. Desconocido: `HIT-T008`, trigger bloqueado. |
| `on.target` | cadena | Solo eventos cuyo `subject` es este ID. |
| `if` | cadena | Condición CEL (§10.2); sin ella, `true`. Inválida: `HIT-T009`, trigger bloqueado. |
| `do` | objetos | Acciones `{action, connector, input}`; `connector` es un **alias** que resuelve el runtime (§10.4). |
| `approval.required` | booleano | Exigir aprobación humana aunque el riesgo sea bajo o medio (`false`). |

Un trigger **NO DEBE** contener secretos: cualquier nombre de miembro que contenga `password`, `secret`, `token`, `apikey`, `api_key` o `credential` (sin distinguir mayúsculas) es un error (`HIT-T007`).

### 4.10 `views`

Una vista guardada es una petición de presentación, independiente de la interfaz que la dibuja.

| Campo | Tipo | Regla |
| --- | --- | --- |
| `id` | cadena | **Obligatorio.** |
| `name` | cadena | Nombre visible. |
| `columns` | cadenas | Claves de las columnas (por ejemplo `name`, `start`, `finish`, `total_slack`). |
| `outlineLevel` | entero | Mostrar resúmenes hasta ese nivel. |
| `filter` | cadena | En la 0.1: `milestone`, `critical`, `negative` (holgura negativa), unidos con `or`. |
| `query`, `layout`, `groupBy` | cadena | Reservados para vistas definidas por SQL (`query`, §12), diseños como `"timeline"` y agrupación. Las implementaciones **DEBEN** conservarlos. |

### 4.11 `extensions`

Un objeto cuyos miembros son espacios de nombres (un dominio invertido o el nombre de un producto, por ejemplo `"com.example.erp"` o `"msproject"`). Cada valor es JSON libre. Los motores **DEBEN** conservar las extensiones que no entienden y **NO DEBEN** dejar que cambien el resultado del cálculo.

### 4.12 `computed`

Lo escribe el motor de programación (§7). Todos los instantes se escriben `YYYY-MM-DDTHH:MM`; las holguras y variaciones en días son días laborables del calendario correspondiente (`minutos / minutos por día`).

| Campo | Contenido |
| --- | --- |
| `engine` | Nombre y versión del motor, por ejemplo `"hitos-core/0.1.0"`. |
| `inputHash` | §3.5. |
| `options` | Opciones de programación distintas de las por defecto (§7.1). |
| `finish` | Fin del proyecto: el mayor fin temprano de las hojas. |
| `criticalPath` | IDs de las hojas críticas, por inicio temprano y, en empate, en orden topológico. |
| `baseline`, `baselineFinish`, `finishVarianceDays` | Línea base activa, su último fin y la variación del fin del proyecto (positiva = atraso), en el calendario del proyecto; `null` sin línea base. |
| `cost`, `actualCost`, `workHours`, `currency`, `baselineCost`, `costVariance` | Totales del proyecto, cuando hay costos o asignaciones. |
| `costByKind` | `{internal, external, fixed}`: el costo del proyecto en recursos propios, de terceros (`kind: external`) y costos fijos (§7.9). |
| `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac` | Valor ganado del proyecto (§7.12), con fecha de estado y una línea base activa con costos. |
| `items` | ID del elemento → resultado (abajo). |
| `calendars` | ID del calendario → calendario resuelto (abajo). |
| `resources` | ID del recurso → carga (abajo); cuando hay asignaciones de trabajo. |

`computed.items[<id>]` de una hoja: `start`, `finish`, `lateStart`, `lateFinish`, `totalSlackMinutes`, `freeSlackMinutes`, `totalSlackDays`, `critical`, `driver` (`{"kind": "project_start" | "status_date" | "actual" | "constraint" | "link", "type"?, "from"?}`), `remainingMinutes` (trabajo pendiente en minutos laborables del calendario del elemento: 0 si está terminado; desde la reanudación hasta `finish` si está empezado; su duración si no ha empezado) y, en un elemento empezado y sin terminar, `resume` (instante en que se reanuda lo pendiente, §7.7); con costos: `cost`, `actualCost`, `remainingCost`, `workHours`, `assignments` (`[{resource, workHours, cost, actualCost, actualWorkHours?}]`), `baselineCost`, `costVariance`; con línea base activa: `baselineStart`, `baselineFinish`, `startVarianceDays`, `finishVarianceDays`; con valor ganado (§7.12) y costo en la línea base: `plannedValue`, `earnedValue`, `scheduleVariance`, `earnedCostVariance`, `spi`, `cpi`, `eac`, `vac`. De un resumen: `start`, `finish`, `summary: true`, más los campos de costo y de línea base.

Todo elemento, hoja o resumen, tiene además `row`: su número de fila, desde 1, en orden de esquema (cada elemento seguido de los que contiene; los hermanos, en el orden de `items`; un `parent` que no existe cuenta como primer nivel). Las interfaces **DEBERÍAN** mostrar este número (como la columna Id de Microsoft Project) y **DEBERÍAN** leer un número escrito donde se espera un elemento (por ejemplo, en una columna de predecesoras) como este número de fila. Las relaciones y demás referencias siguen usando el ID del elemento: insertar, mover o eliminar elementos renumera las filas sin cambiar ninguna relación.

`computed.calendars[<id>]`: `week` (`"1"`…`"7"` → tramos), `hoursPerDay`, `hoursPerWeek`, `base` y `exceptions` (las excepciones efectivas, cada una con `source`, el calendario del que viene). Las interfaces **DEBERÍAN** usarlo en lugar de resolver la herencia por su cuenta.

`computed.resources[<id>]`: `workHours`, `cost`, `actualCost`, `peakPercent` (la mayor carga diaria en porcentaje de una unidad a jornada completa), `overallocatedDays` y `firstOverallocation`.

## 5. Archivos relacionados

### 5.1 Programa

Un programa es un `.hitos` con `subprojects` en lugar de tareas propias. Combina varios planes en un solo grafo sin copiarlos.

```json
{"hitos": "0.1", "project": {"id": "puerto", "name": "Puerto", "start": "2027-01-04"},
 "subprojects": [{"id": "norte", "source": "norte.hitos"},
                 {"id": "sur", "source": "sur.hitos", "lastKnown": {"start": "2027-01-04T08:00", "finish": "2027-03-12T17:00"}}],
 "links": [{"from": "norte:M3", "to": "sur:E1", "type": "FS"}]}
```

- Los IDs de subproyecto **NO DEBEN** contener `:`, `/` ni `~` (`HIT-M010`). En la 0.1 un subproyecto **DEBE** ser un plan, no un programa (`HIT-M012`).
- Las relaciones entre proyectos usan `<subproyecto>:<elemento>` (`HIT-M013`).
- Combinar produce un documento Hitos normal en el que cada subproyecto es un resumen de nivel 1 y sus elementos llevan el prefijo `<subproyecto>:`. Los archivos de los subproyectos no cambian.
- Un subproyecto no disponible usa sus fechas `lastKnown` y se marca desactualizado (`HIT-M001`); sus relaciones pasan a informativas. Sin `lastKnown` es un error (`HIT-M011`). Los triggers de los subproyectos no se combinan (`HIT-M004`).
- Las interfaces llaman **cartera** a un programa cuando lo muestran como resumen de sus planes (§7.15). `project.portfolio` guarda los umbrales de ese resumen.

### 5.2 Fondo de recursos (`.hitos-pool`)

Un documento JSON `{"hitosPool": "0.1", "resources": [...]}` con los recursos compartidos entre planes y sus `aliases` aprendidos. Al emparejar un plan con un fondo, cada recurso se compara por correo, nombre sin tildes ni mayúsculas, alias, diminutivos y parecido. Una implementación **NO DEBE** unir dos recursos sin una decisión humana, salvo que su correo sea idéntico.

### 5.3 Paquete (`.hitosz`)

Un ZIP con `plan.hitos`, una carpeta `attachments/` y `manifest.json`. El manifiesto lista cada adjunto con su SHA-256; un lector **DEBE** informar de cualquier adjunto cuyo hash no coincida o que falte. *(Definido, aún sin implementar; ver Apéndice D.)*

### 5.4 Historial y estado del runtime (informativo)

Las implementaciones guardan el historial y el estado del runtime **fuera** del plan, a su lado: la implementación de referencia usa `.hitos-history/<archivo>/` para deshacer y rehacer, y `.hitos-runtime/<id del proyecto>/` para activaciones, registro de ejecuciones y conectores (Apéndice C). Por eso copiar un `.hitos` nunca copia una autorización.

### 5.5 Referencias entre proyectos

*(Definido para la 0.2; implementado salvo el modo maestro y el envío de solicitudes por conectores; ver Apéndice D. Un lector de la 0.1 conserva estos miembros sin interpretarlos, §3.3.)*

Un plan puede mostrar otros planes junto a sus propias tareas y vincularse a ellos sin copiarlos. Cada plan sigue siendo dueño de sus datos: lo que cambia en el original se ve en quien lo referencia, y nadie cambia el plan de otro sin poder escribir su archivo.

```json
{"hitos": "0.2",
 "project": {"id": "obra-norte", "name": "Obra norte", "start": "2027-03-01", "owner": "Ana Pérez"},
 "references": [{"id": "montaje", "project": "3f2a9c1e-5b7d-4e2a-9c1f-8d6e4b2a7c10", "source": "../montaje/montaje.hitos"}],
 "items": [{"id": "T12", "name": "Montaje mecánico", "duration": "5d",
            "publish": {"key": "montaje-mecanico", "as": "needs", "from": "montaje#piezas-en-obra"}}],
 "links": [{"from": "montaje#piezas-en-obra", "to": "T12", "type": "FS"}]}
```

**Identidad y numeración.**
- Un proyecto se identifica por `project.id`, no por la ruta de su archivo. `source` solo dice dónde encontrarlo: cambiarlo no cambia ningún vínculo.
- Cada referencia tiene además un nombre corto local, su `id` (`montaje`), elegido por quien la añade. Fuera de su plan, un elemento publicado se nombra `<referencia>#<clave>`, y cualquier elemento, al mostrarlo o editarlo junto a otros planes, `<referencia>:<id>`. Así el `project.id` puede ser un UUID sin que nadie tenga que escribirlo.
- `row` (§4.12) es solo de presentación. En una vista con varios planes se numera de corrido y la interfaz **DEBERÍA** mostrar además el proyecto de cada fila. Un número de fila **NO DEBE** guardarse en ningún plan.

**`references`**: array de objetos.

| Campo | Tipo | Significado |
| --- | --- | --- |
| `id` | cadena | **Obligatorio.** Nombre corto local: sin `:`, `#`, `/` ni `~`, sin repetirse y distinto de los IDs de los elementos propios (`HIT-M020`). |
| `project` | cadena | **Obligatorio.** `project.id` del plan referenciado, que lo identifica aunque cambie de nombre o de carpeta (`HIT-M020` si falta). Si el archivo leído tiene otro, también `HIT-M020`, y se usa `cache`. |
| `source` | cadena | Ruta relativa al archivo que contiene la referencia. |
| `refresh` | `auto`, `manual` | `auto` (por defecto): se relee al abrir y, mientras está abierto, cada vez que el archivo cambia. `manual`: copia fija hasta que el usuario pide actualizarla. |
| `edit` | booleano | `true`: modo maestro (abajo). Por defecto `false`: solo lectura. |
| `cache` | objeto | Lo que se vio en la última lectura: `readAt` (instante UTC, ISO 8601), el `name` del proyecto e `items`, sus elementos visibles con `id`, `type`, `name`, `parent`, `start`, `finish`, `percentComplete` y `publish`. Lo escribe la implementación. |

Un plan referenciado se calcula con su propia `cache`, sin leer más archivos: dos planes **PUEDEN** referenciarse mutuamente sin crear un bucle.

Los elementos de los otros planes solo existen en el cálculo: el motor los publica en `computed.items` como `<referencia>:<id>`, después de los propios y bajo un resumen `<referencia>`, y los describe en `computed.references`. El documento **NO DEBE** contenerlos. Entran con sus fechas fijas, sus avisos no se repiten en este plan y no cuentan para su fin ni para su ruta crítica: el fin de un plan es el de sus propios elementos.

**Publicación**: `items[].publish`.

| Campo | Tipo | Significado |
| --- | --- | --- |
| `key` | cadena | **Obligatorio.** Nombre público, único en el plan, sin `:`, `#`, `/` ni `~` (`HIT-M021`). No cambia aunque cambien el `id` o el nombre del elemento. |
| `as` | `delivers`, `needs` | `delivers`: otros planes pueden depender de este elemento. `needs`: este elemento depende de algo de fuera. |
| `from` | cadena | Solo con `needs`: el `<referencia>#<clave>` del que depende, si se conoce. |

`project.share` decide qué ve quien referencia el plan: `full` (por defecto) muestra todos sus elementos; `published`, solo los publicados y los resúmenes que los contienen, por ejemplo para compartir con alguien de fuera. Ninguno de los dos es una protección: quien puede leer el archivo puede verlo entero. La interfaz **DEBERÍA** mostrar cada plan referenciado plegado y distinguir sus elementos publicados. La caché guarda además `start` y `finish` del plan entero: un plan que no publica nada se muestra como un solo elemento con esas fechas. En ningún caso se copian a `cache` costos, tarifas, recursos, correos ni notas (§16).

**Vínculos entre proyectos.**
- Un vínculo de `links` **PUEDE** tener como `from` o `to` un elemento de un plan referenciado: `<referencia>#<clave>` si está publicado, o `<referencia>:<id>` si no. El otro extremo **DEBE** ser un elemento propio: no se crean vínculos dentro de otro plan (`HIT-M022`).
- Vincularse a un elemento no publicado se permite con un aviso (`HIT-M027`): forma parte de la planificación interna del otro plan, que puede cambiar o desaparecer sin que su dueño sepa que alguien depende de ella. Los elementos publicados son compromisos y la interfaz **DEBERÍA** recomendarlos.
- Si el extremo externo es la predecesora, sus fechas son un dato fijo, como un dato real: mueven al elemento propio y no se recalculan.
- Si el extremo externo es la sucesora, **NO DEBE** moverse. Si el elemento propio termina tarde para él, el motor informa `HIT-M023` con los días de atraso en el calendario del elemento propio, y su holgura es negativa. Solo se mueve si su dueño acepta el vínculo en su propio plan (solicitudes de vínculo, abajo).
- Al añadir un vínculo con otro plan, la implementación **DEBERÍA** ofrecer publicar el elemento propio (`needs` si depende, `delivers` si el otro depende de él) para que el otro plan lo vea y pueda vincularse desde su lado.
- Si una clave deja de existir o de publicarse, el vínculo queda roto (`HIT-M024`): se conserva con la última fecha de `cache` y **NO DEBE** borrarse solo. Para ello, al guardar una caché nueva, la implementación **DEBE** conservar en ella los elementos con una clave vinculada desde este plan que el otro dejó de publicar, marcados con `gone: true`. Vincularse a una clave que nunca se publicó es `HIT-M022`. Lo mismo vale para un `<referencia>:<id>` cuyo elemento desaparece. Si el elemento de una clave retirada sigue visible (el plan lo comparte todo), el vínculo sigue sus fechas actuales, con el mismo aviso.
- Un ciclo entre los elementos que una vista conoce se informa con su cadena completa (`HIT-G001`). Un ciclo que pasa por elementos no publicados de otro plan no se puede detectar; se manifiesta como `HIT-M023` en los planes implicados.

**Solicitudes de vínculo**. Que un elemento ajeno se mueva por un cambio de otro plan lo decide su dueño, no quien crea el vínculo.
- Cuando un elemento propio pasa a ser predecesora de un elemento de otro plan, la implementación **DEBERÍA** enviar una solicitud al dueño de ese plan. Sin servidor, la escribe en `<archivo del otro>.requests`, junto a su plan: es la única escritura permitida en su carpeta y **NO DEBE** tocar su `.hitos`. Entre equipos sin carpeta común, la solicitud viaja como evento `hitos.link.requested` por los conectores (§10.4) y la respuesta como `hitos.link.answered`.
- `.requests` es un array JSON. Cada solicitud tiene `id`; `from` (`project`, `name`, `owner` y `source`, la ruta del plan solicitante relativa al que la recibe); `link` (`from`, el elemento solicitante con su clave publicada; `to`, el id del elemento que la recibe; `type`; `lag`); `createdAt`; `state` (`pending`, `accepted`, `rejected`, `withdrawn`); `answeredAt` y `answeredBy`.
- Abrir un plan **NO DEBE** aplicar ninguna solicitud. La interfaz muestra las pendientes y su dueño decide.
- **Aceptar** es una transacción en el plan que la recibe: añade la referencia al plan solicitante, si no la tenía, y el vínculo `<referencia>#<clave> → <elemento>`. Desde entonces su elemento sigue a esa predecesora como a cualquier otra.
- **Rechazar** no cambia su plan y queda anotado: la misma solicitud (mismo plan, mismos dos elementos y mismo tipo) **NO DEBE** volver a mostrarse. Su dueño **PUEDE** revisar las rechazadas y aceptarlas más tarde.
- El plan solicitante muestra el estado de cada vínculo: pendiente, aceptado o rechazado. Mientras no se acepta, el vínculo es solo una comprobación (`HIT-M023`).
- Si el solicitante quita su vínculo, una solicitud pendiente pasa a `withdrawn`. Una aceptada no se toca en el otro plan: su dueño recibe un aviso y decide si quita su vínculo.
- **Ciclos entre planes.** Antes de aceptar, la implementación **DEBE** comprobar, con lo que cada plan ve del otro, si el vínculo cierra un ciclo, y en ese caso no aceptarlo (`HIT-M028`). Si las fechas de los planes cambian en cada lectura sin que nadie los edite (un ciclo por elementos que no se ven), **DEBE** dejar de actualizar automáticamente y avisar en los planes implicados (`HIT-M029`).

**Disponibilidad.** Si `source` no se puede leer, se usa `cache` y la referencia se marca desactualizada (`HIT-M001`); sin `cache` es un error (`HIT-M011`): la referencia no se muestra y sus vínculos se ignoran. Calcular sin leer los archivos (por ejemplo, en el visor) usa `cache` sin avisar. Los triggers de un plan referenciado nunca se ejecutan desde otro plan (`HIT-M004`).

**Modo maestro** (`edit: true`).
- Se pueden editar los elementos del plan referenciado. Cada cambio se guarda en el archivo al que pertenece el elemento, con su `id` sin prefijo.
- Un vínculo entre dos planes se guarda en el plan del elemento sucesor, con la sintaxis `<referencia>#<clave>` de ese plan. Si la predecesora no estaba publicada, se publica en su plan en la misma transacción. Así cada plan se calcula también solo, sin el maestro.
- Una transacción que toca varios archivos **DEBE** aplicarse en todos o en ninguno, y deshacerla la revierte en todos.
- Si un archivo cambió en disco desde que se leyó, la transacción **DEBE** rechazarse (`HIT-M025`) y ese plan recargarse antes de reintentarla.
- Un archivo maestro es un plan con `references` y sin elementos propios. Un programa de la 0.1 (§5.1) se lee como un maestro de solo lectura con `share` completo.

**Insertar** (copiar otro plan dentro de este) **PUEDE** anotar en el resumen insertado `origin: {"project", "source", "readAt"}` para compararlo más adelante con el original. Después de insertar, el plan copiado no tiene ninguna relación con el original.

**Dueño y edición en curso.**
- `project.owner` es el nombre de quien controla el plan. Si el usuario local no es el dueño, la interfaz **DEBERÍA** abrir el plan en solo lectura (`HIT-M026`, informativo) y ofrecer usarlo como referencia, hacer una copia propia o editarlo igualmente tras confirmarlo; esto último queda en el historial. Sin `owner`, cualquiera edita.
- Mientras alguien edita un plan, la implementación **DEBERÍA** mantener junto al archivo `<archivo>.lock` con `{"user", "host", "since", "heartbeat"}`, renovar `heartbeat` al menos cada minuto y borrarlo al terminar. Quien abre un plan con un `.lock` ajeno lo ve en solo lectura y se actualiza cuando el otro guarda (`HIT-M026`). Un `.lock` con `heartbeat` de más de 10 minutos se considera abandonado y **PUEDE** ignorarse.
- El nombre del usuario local viene de la configuración de la implementación, nunca del plan. Abrir o editar un plan **NO DEBE** escribir marcas dentro del `.hitos`.
- Estas marcas son acuerdos entre personas, no control de acceso: quien puede escribir el archivo puede cambiarlo. Los permisos por usuario pertenecen a un servidor y quedan fuera de esta especificación.

## 6. Validación y diagnósticos

La validación decide si un archivo puede abrirse, calcularse o activar sus triggers. **DEBE** ejecutarse antes que cualquier otro motor, **NO DEBE** modificar el archivo y **DEBERÍA** devolver todos los problemas de una vez en lugar de parar en el primero.

Cada diagnóstico es un objeto:

| Campo | Contenido |
| --- | --- |
| `code` | `HIT-` + letra de familia + tres dígitos. |
| `severity` | `error`, `warning` o `info`. |
| `path` | Ubicación como JSON Pointer ([RFC 6901]); los elementos de un array **PUEDEN** indicarse por índice (`/items/3/duration`) o por ID (`/items/T4`). |
| `message` | Explicación legible. |
| `fix` | Corrección sugerida, OPCIONAL. |

Un ciclo **DEBE** informarse con su cadena completa (`A → B → C → A`), no con un solo elemento.

### 6.1 Familias de códigos

| Familia | Significado | Ejemplos | Efecto |
| --- | --- | --- | --- |
| `HIT-S` | Sintaxis y sistema: JSON o UTF-8 inválido, archivo que no se puede leer o escribir | `S001` JSON inválido | No abre |
| `HIT-E` | Estructura: campos ausentes o mal formados | `E002` falta la versión, `E003` falta el inicio, `E008` duración inválida, `E012` tramo o excepción inválidos, `E013` calendario sin tiempo laborable, `E014` calendario base o tipo de relación inválidos, `E021` sin tiempo laborable común con sus recursos, `E023` `responsible` o `blocked` inválidos | Abre; no calcula |
| `HIT-R` | Referencias: IDs inexistentes o duplicados | `R001` calendario inexistente, `R002` ID duplicado, `R003` elemento o recurso inexistente, `R005` línea base activa inexistente | Abre; no calcula |
| `HIT-G` | Grafo: ciclos y jerarquía inválida | `G001` ciclo, `G002` padre que no es resumen o jerarquía circular, `G004` resumen relacionado con su propio contenido | Abre; no calcula |
| `HIT-T` | Triggers | `T007` secreto en un trigger (error), `T008` evento desconocido, `T009` CEL inválido (avisos; el trigger queda bloqueado) | Según severidad |
| `HIT-C` | Conflictos de programación | `C010` holgura negativa: aviso, o error si la causa una restricción MSO/MFO | Calcula e informa |
| `HIT-Q` | Calidad | `Q020` tarea sin sucesora, `Q021` sin predecesora, `Q022` relación con un resumen vacío, `Q030` avance sin inicio real (se ignora), `Q031` dato real posterior a la fecha de estado, `Q040` recurso sobreasignado | Solo aviso |
| `HIT-V` | Revisión del plan (§6.2) | `V001` duración larga, `V011` fecha límite incumplida, `V031` debería haber terminado | Solo los informa la revisión |
| `HIT-M` | Programas y multiproyecto | `M001` subproyecto desactualizado, `M002`–`M004`, `M010`–`M013`; `M020`–`M029` referencias entre proyectos (0.2, §5.5) | Según severidad |
| `HIT-P` | Transacciones | `P001` operación inválida | Transacción rechazada |
| `HIT-X` | Notas del informe de conversión: `X1xx` aproximado al importar, `X2xx` perdido al importar, `X3xx` exportación a MSPDI, `X4xx` Excel/CSV | `X102` tarea manual programada automáticamente, `X307` disponibilidad por periodos perdida | Se informa |

Cualquier diagnóstico de severidad `error` de las familias `S`, `E`, `R`, `G`, o `T007`, **DEBE** impedir el cálculo. Los códigos son estables: un código **NO DEBE** reutilizarse con otro significado en una versión posterior.

### 6.2 Revisión del plan

La revisión del plan es una lectura exacta y determinista de un plan calculado que señala lo que cuestionaría un planificador con experiencia. Nunca modifica el plan y no es validación: un plan con hallazgos se sigue calculando. Ofrecer la revisión es **OPCIONAL**; un motor que la ofrezca **DEBE** seguir esta sección, y los casos `revision-*` de la suite (§14.2) la comprueban.

**Interfaz.** `review(documento, opciones, idioma)` devuelve `{findings, summary, options}` o, si el plan no se puede calcular, sus diagnósticos de error. Cada hallazgo tiene `code`, `severity` (`error`, `warning`, `info`), `category` (`structure`, `schedule`, `resources`, `tracking`), `item` (un ID o `null`), `items` **OPCIONAL** (todos los elementos afectados), `title`, `message` y `hint` (para personas, en el idioma pedido) y `data` (los números del hallazgo: días laborables, holgura, porcentajes, instantes). `summary` cuenta `errors`, `warnings`, `infos`, `total` y `byCategory`; `options` repite los umbrales efectivos. Los hallazgos se ordenan por gravedad, luego por la primera fila (§4.12) de los elementos afectados (los del proyecto primero) y luego por código e ID.

**Umbrales.** En días laborables del calendario del elemento (el del proyecto para el proyecto): `maxDurationDays` 20, `maxLagDays` 10, `nearCriticalDays` 2, `projectSlipDays` 0, `milestoneSlipDays` 5; `progressTolerance` 25 puntos; `groupAbove` 10; `deadlineClasses` `["payment"]`; `ignore` (códigos que no se informan). El plan **PUEDE** fijarlos en `project.review`; las opciones de quien llama mandan sobre el plan, y los valores inválidos del plan se ignoran. Quien llama **PUEDE** además filtrar por categoría (`only`) y gravedad mínima (`min`).

**Agrupación.** Cuando un código da más de `groupAbove` hallazgos por elemento, se **DEBEN** informar como un solo hallazgo con `item: null`, todos los IDs en `items` y `data: {count, details}`, donde `details` lleva el `data` de cada elemento más `item`.

No se informan los elementos terminados (fin real, o inicio real y 100 %), salvo donde se indica. Las fechas «previstas» son las de la línea base activa; para un elemento que no está en ella, las que calcula el motor para el mismo plan sin `statusDate`.

| Código | Categoría, gravedad | Se informa cuando |
| --- | --- | --- |
| `HIT-Q021` | structure, warning | Una tarea no tiene relaciones de entrada ni fecha de restricción y no es el primer elemento no resumen por orden de fila |
| `HIT-Q020` | structure, warning | Una tarea no tiene relaciones de salida y no termina en el fin del proyecto |
| `HIT-V001` | structure, info | La duración de una tarea supera `maxDurationDays` |
| `HIT-V002` | structure, warning | Una tarea tiene una restricción MSO, MFO, SNLT o FNLT |
| `HIT-V003` | structure, info | Una relación escrita (no `info`) tiene un desfase mayor que `maxLagDays`; `item` es la sucesora |
| `HIT-V004` | structure, warning | Una relación escrita (no `info`) tiene un desfase negativo (adelanto) |
| `HIT-V005` | structure, warning | Un hito cuya `class` está en `deadlineClasses` no tiene fecha límite |
| `HIT-V006` | structure, warning | Dos o más elementos bajo el mismo padre se llaman igual (sin espacios en los extremos ni distinguir mayúsculas) |
| `HIT-V007` | structure, info | Un resumen es extremo de relaciones escritas (§7.5) |
| `HIT-C010` | schedule, error | Holgura total negativa, salvo en el elemento informado con `HIT-V011` |
| `HIT-V010` | schedule, info | La holgura total es positiva y menor que `nearCriticalDays` |
| `HIT-V011` | schedule, error | El fin es posterior a la fecha límite |
| `HIT-V012` | schedule, warning | El fin cumple la fecha límite con menos de `nearCriticalDays` de margen |
| `HIT-V013` | schedule, warning | El fin del proyecto supera en más de `projectSlipDays` el último fin de la línea base activa |
| `HIT-V020` | resources, warning | El plan tiene recursos de trabajo y una tarea con duración > 0 no tiene ninguno asignado |
| `HIT-Q040` | resources, warning | Un recurso está sobreasignado (§7.9); `items` son sus tareas en los días sobreasignados |
| `HIT-V021` | resources, warning | Un recurso de trabajo está asignado en días laborables de la tarea en que su disponibilidad es 0 |
| `HIT-V031` | tracking, warning | Con `statusDate`: el fin previsto es anterior o igual a la fecha de estado y el elemento no está terminado |
| `HIT-V030` | tracking, warning | Con `statusDate`: una tarea sin empezar (duración > 0) tiene el inicio previsto antes de la fecha de estado (y no tiene `HIT-V031`) |
| `HIT-V032` | tracking, warning | Con `statusDate`: en una tarea empezada, el % esperado (tiempo laborable transcurrido del inicio previsto a la fecha de estado sobre la duración prevista) supera al informado en más de `progressTolerance` |
| `HIT-V033` | tracking, info | Lo mismo, con el % informado por encima del esperado |
| `HIT-V034` | tracking, warning | Con línea base: una tarea empezada termina después de su fin en la línea base (y no tiene `HIT-V031`) |
| `HIT-V035` | tracking, warning | Con línea base: un hito termina más de `milestoneSlipDays` después de su fin en la línea base (y no tiene `HIT-V031`) |

`HIT-Q020`, `HIT-Q021`, `HIT-Q040` y `HIT-C010` conservan su significado de §6.1; la revisión los aplica con las excepciones de arriba y con su propia gravedad.

## 7. Programación

### 7.1 Interfaz

La programación es una función pura:

```
schedule(documento, { statusDate?, progressMode, criticalSlack }) -> { computed, diagnostics }
```

- `statusDate`: por defecto, `project.statusDate`.
- `progressMode`: `retained` (por defecto) u `override` (§7.7).
- `criticalSlack`: minutos laborables, por defecto `0` (§7.8).

Las opciones distintas de las por defecto **DEBEN** quedar en `computed.options`.

### 7.2 Algoritmo

1. Validar (§6) y convertir instantes y duraciones a minutos laborables.
2. Resolver los calendarios (§7.3) y expandir las relaciones con resúmenes (§7.5).
3. Construir el grafo de hojas; los resúmenes no son nodos de trabajo. Las relaciones `info` no son aristas a efectos de fechas.
4. Ordenar las hojas topológicamente con el algoritmo de Kahn; los empates **DEBEN** resolverse por ID en orden lexicográfico ascendente byte a byte. Un ciclo es `HIT-G001` con su cadena.
5. Pasada adelante: calcular `ES` y `EF` (§7.4, §7.6, §7.7).
6. Fin del proyecto = el mayor `EF`. Pasada atrás desde él: calcular `LS` y `LF`.
7. Si hay elementos ALAP sin empezar, fijar su inicio más temprano en su `LS` y repetir una vez las pasadas adelante y atrás.
8. Calcular holguras, ruta crítica y factores determinantes (§7.8); costos y cargas (§7.9); variación contra la línea base (§7.10).
9. Agregar los resúmenes: inicio = el menor inicio de sus hojas, fin = el mayor fin.
10. Sellar `computed` con `inputHash`, `engine` y `options`.

Una tarea con duración > 0 empieza en el primer minuto laborable en su inicio calculado o después (por ejemplo, la sucesora de una tarea que termina a las 17:00 empieza a las 08:00 del siguiente día laborable). Un hito o una tarea de duración cero se sitúa exactamente en su instante calculado.

### 7.3 Calendarios

- **Resolución.** Un calendario sin `base` parte de la semana por defecto (`workdays` `[1..5]`, `shifts` `08:00-12:00`, `13:00-17:00`) y no hereda excepciones. Un calendario con `base` parte de su base ya resuelta. Si declara `workdays` o `shifts`, su semana se reconstruye con ellos (el que falte de los dos se hereda). Después se aplican su `week`, su `hoursPerDay` y sus excepciones, que sustituyen a las heredadas del mismo día. Una base **PUEDE** ser `standard`. Sigue el modelo de Microsoft Project: el calendario de una persona parte del general y añade sus ausencias, así que un festivo nuevo del proyecto llega a todos.
- **Calendario aplicable.** Un elemento usa su `calendar` o el del proyecto. Si `useResourceCalendars` no es `false` y el elemento tiene recursos de trabajo con calendario propio, su calendario efectivo es la intersección del calendario explícito del elemento (si lo declara) con los de todos esos recursos; sin calendario explícito, la intersección de los calendarios de los recursos. Si la intersección no tiene tiempo laborable en el año siguiente al inicio del proyecto, es `HIT-E021`.
- **Duración del día.** Las duraciones y desfases en días se convierten con las `hoursPerDay` del calendario declarado del elemento (o del proyecto); los desfases, con las de `lagCalendar` o, por defecto, del calendario de la sucesora.
- **Aritmética laborable.** Sumar `n` minutos laborables a un instante avanza por los tramos laborables; restar retrocede. Los resultados **DEBEN** ser enteros exactos.

### 7.4 Relaciones

| Tipo | Pasada adelante | Pasada atrás |
| --- | --- | --- |
| FS | ES(s) ≥ EF(p) + lag | LF(p) ≤ LS(s) − lag |
| SS | ES(s) ≥ ES(p) + lag | LS(p) ≤ LS(s) − lag |
| FF | EF(s) ≥ EF(p) + lag | LF(p) ≤ LF(s) − lag |
| SF | EF(s) ≥ ES(p) + lag | LS(p) ≤ LF(s) − lag |

- Cada nodo toma el valor más restrictivo de todas sus relaciones, restricciones y el inicio del proyecto.
- El desfase se cuenta en `lagCalendar` si existe y, si no, en el calendario de la sucesora; la duración propia de la sucesora, en su calendario.
- Un desfase porcentual vale `round(duración(p) × n / 100)` minutos laborables, con las mitades redondeadas lejos de cero.

| Fuerza | Efecto |
| --- | --- |
| `hard` | Restringe las fechas. |
| `preferred` | Restringe las fechas igual que `hard`; marca la relación como renegociable (por personas o agentes). |
| `info` | No afecta a fechas ni holguras; solo aparece en consultas y vistas. |

### 7.5 Resúmenes

- Una relación desde o hacia un resumen vale para todas sus hojas: hacia un resumen, cada hoja espera; desde un resumen, la sucesora espera a todas.
- Una relación entre un resumen y un elemento que contiene es inválida (`HIT-G004`). Una relación con un resumen sin hojas no tiene efecto (`HIT-Q022`).
- Las fechas de un resumen se agregan (§7.2, paso 9); los resúmenes no tienen holgura propia.

### 7.6 Restricciones y fechas límite

| Restricción | Regla |
| --- | --- |
| ASAP | Por defecto: el elemento queda en sus fechas tempranas. |
| ALAP | Tras la pasada atrás, el elemento pasa a sus fechas tardías y sus sucesoras se recalculan (§7.2, paso 7). |
| SNET, FNET | Límite inferior en la pasada adelante (sobre el inicio o sobre el fin). |
| SNLT, FNLT | Límite superior solo en la pasada atrás; nunca mueven el elemento. |
| MSO, MFO | Fijan el inicio (o el fin) en la pasada adelante con independencia de la lógica, y limitan `LF` en la pasada atrás. |

El motor **NO DEBE** resolver un conflicto en silencio. Si la lógica o un límite superior no pueden cumplirse, el elemento conserva su fecha, la holgura pasa a ser negativa y se emite `HIT-C010` (error si el elemento tiene MSO/MFO, aviso en otro caso). Una `deadline` nunca mueve el elemento: solo limita `LF`, así que incumplirla produce holgura negativa y `HIT-C010`.

### 7.7 Avance real

- Las fechas reales y el trabajo pendiente declarado nunca se recalculan.
- Con `actualStart` y `actualFinish`, el elemento queda fijo en esas fechas.
- Solo con `actualStart`: lo hecho = `round(duración × percentComplete / 100)`, contado desde el inicio real; lo pendiente = `remainingDuration` si existe y, si no, `duración − hecho`. Lo pendiente se reanuda en lo más tarde entre (inicio real + lo hecho) y `statusDate`; con `retained` respeta además las relaciones y restricciones del elemento; con `override` las ignora. Fin = reanudación + pendiente.
- Un elemento sin empezar con duración > 0 **NO DEBE** empezar antes de `statusDate`.
- El motor expone la reanudación y lo pendiente en `computed` (`resume`, `remainingMinutes`, §4.12), para que las interfaces no recalculen esta regla.
- Un avance sin `actualStart` se ignora (`HIT-Q030`). Un dato real posterior a `statusDate` produce `HIT-Q031`.
- Un elemento está **terminado** si tiene `actualFinish`, o `actualStart` y `percentComplete = 100`.

### 7.8 Holguras, ruta crítica y factor determinante

- **Holgura total:** minutos laborables, en el calendario del elemento, de `EF` a `LF` (en elementos de duración cero, de `ES` a `LS`). **PUEDE** ser negativa.
- **Holgura libre:** el mínimo, entre las relaciones no `info` con sus sucesoras, de lo que el elemento puede atrasarse sin mover a esa sucesora, y nunca más que el tiempo hasta el fin del proyecto; nunca negativa.
- **Ruta crítica:** hojas no terminadas con holgura total ≤ `criticalSlack`, ordenadas por `ES`.
- **Factor determinante:** para cada hoja, lo que fijó su inicio temprano: `project_start`, `status_date`, `actual`, `constraint` (con su tipo) o `link` (con predecesora y tipo). Es la base de las funciones de explicación.

### 7.9 Recursos y costos

- **Trabajo:** una asignación de trabajo hace `duración × unidades`, donde la duración incluye la reestimación (hecho + pendiente).
- **Estimación de una asignación:** trabajo: el trabajo `W` se paga hora a hora con la tarifa vigente cuando se hace: el lapso `[inicio, fin)` del elemento se corta en el `from` de cada tarifa, cada tramo toma la parte de `W` proporcional a sus minutos laborables (redondeo acumulado al minuto) y sus horas pagan su `hour`; de `W`, las horas de `overtimeWork` pagan en cambio la tarifa `overtime` vigente al inicio; más el `perUse` de la tarifa del inicio. Material: `cantidad × perUnit + perUse`; costo: `amount` (tarifa del inicio). Los resultados intermedios se redondean al céntimo.
- **Avance `p`** de un elemento: 100 con `actualFinish`, `percentComplete` si ha empezado, 0 si no.
- **Real y restante.** Las partes de un elemento sin trabajo anotado (asignaciones sin `actualWork` y `fixedCost`) suman `E`; su costo real es `E × p / 100` (al céntimo, mitades hacia arriba) y su restante el resto. Una asignación con `actualWork` (`AW` horas) tiene costo real = `AW` pagadas como arriba en `[inicio, reanudación)` (reanudación: §7.7; el fin si terminó; el inicio si no empezó), más `perUse` una vez empezada; su trabajo restante es `W − W × p / 100` (al minuto), pagado en `[reanudación, fin)`; las horas extra se reparten por igual en el trabajo. Su trabajo es `AW` + trabajo restante.
- **Costo de un elemento** = costo real + costo restante. El costo real es `actualCost` si se declara (sustituye al calculado); si no, la suma de arriba. El restante siempre se calcula. Así un sobrecosto declarado se ve en el costo, los resúmenes y el proyecto, y un elemento terminado cuesta lo gastado. Los costos suben a los resúmenes y al proyecto.
- **Parte de cada asignación.** El restante de las partes sin trabajo anotado se reparte en proporción a sus estimaciones; el real, en proporción a lo que ha gastado cada parte (o a las estimaciones, si aún nada), siempre con redondeo acumulado para que las partes sumen exacto. El `cost` y `actualCost` de una asignación en `computed` son su parte; `computed.resources` y `costByKind` las suman.
- **Asignaciones de un resumen:** trabajan todo el lapso del resumen (de su inicio a su fin, §7.4) en el calendario del resumen, como una tarea de esa duración: trabajo = minutos laborables del lapso × unidades, y costo como arriba con la tarifa vigente al inicio del resumen. Su costo se suma al costo propio del resumen y sube como cualquier otro. Su avance es el del resumen: la media del `percentComplete` de §7.9 de sus tareas descendientes, ponderada por `duration` y redondeada a la unidad (mitades hacia arriba); si no suman duración, 100 cuando todas sus tareas e hitos descendientes han terminado y 0 si no. Real y restante como arriba con ese avance; su reanudación es el instante tras esa parte de los minutos laborables del lapso.
- **Carga y sobreasignación:** la carga diaria de un recurso de trabajo es la suma, sobre sus asignaciones, de los minutos laborables del elemento ese día × unidades (en un resumen, los de su lapso). La capacidad de ese día es los minutos laborables del calendario del recurso × la disponibilidad aplicable (§4.6). Un día con más carga que capacidad está sobreasignado: `HIT-Q040` y `computed.resources`.
- **Uso por periodos (informativo).** Las herramientas que muestran el uso (la vista de recursos, `fn: "usage"` de la interfaz WASM) suman la carga diaria de un periodo (un día, una semana de lunes a domingo, un mes natural) y la dividen por los minutos laborables del calendario del recurso en ese periodo: porcentaje de una persona a jornada completa, redondeado a la unidad (mitades hacia arriba). El periodo está sobreasignado si lo está alguno de sus días, y su pico es el mayor porcentaje diario.
- **Costo por periodo (§7.9.1).** Cada parte de §7.9 cae en el tiempo en los días laborables del calendario del elemento: la parte real repartida en `[inicio, reanudación)` en proporción a los minutos laborables; la restante en `[reanudación, fin)` según la acumulación de su recurso (`accrue`) o del costo fijo (`fixedCostAccrual`): `start` el primer día laborable, `prorated` en proporción a los minutos laborables, `end` el último; siempre con redondeo acumulado. Sin tiempo laborable en el lapso, el día de su inicio (`end`: de su fin). La línea base de cada hoja (y el `ownCost` de un resumen en la línea base) se reparte por igual en sus fechas de línea base, como el valor planificado de §7.12; un hito cuenta en su fin. Los periodos (días, semanas de lunes a domingo, meses naturales) suman los días; los acumulados cuentan desde el primer día del proyecto. La acumulación cambia cuándo cae un costo, nunca cuánto es. Las herramientas lo muestran como tabla y curva S (`hitos costs`, `fn: "cost_periods"`).
- La disponibilidad y la sobreasignación **NO DEBEN** mover fechas por sí solas: solo lo hace `levelingDelay` (§7.13), que escribe la redistribución. Las ausencias de un recurso (excepciones de su calendario) sí mueven fechas, por §7.3.

### 7.10 Líneas base

- Congelar una línea base copia, para cada elemento, el inicio, fin, duración (tareas), costo y trabajo calculados en ese momento a `baselines[].items`. **PUEDE** congelarse solo una parte, para añadir elementos creados después sin tocar el resto.
- Con una línea base activa, `computed` añade los campos de §4.12. La variación se mide en días laborables del calendario del elemento (el del proyecto para su fin); positiva es atraso.

### 7.11 Recálculo incremental

Un motor **PUEDE** recalcular solo los nodos afectados por un cambio, pero el resultado **DEBE** ser idéntico al de un cálculo completo. La suite de conformidad compara resultados, no métodos.

### 7.12 Valor ganado

Con `project.statusDate` (`S`) y una línea base activa que guarde costos, cada hoja con costo en la línea base (`BAC`, su `cost`) y fechas de línea base `bs`–`bf` obtiene:

- **Valor planificado (`plannedValue`, PV)** = `BAC × trabajo(bs, min(max(S, bs), bf)) / trabajo(bs, bf)`, donde `trabajo` son los minutos laborables del calendario del elemento. Si `trabajo(bs, bf)` es 0 (un hito), PV = `BAC` cuando `S ≥ bf` y 0 si no.
- **Valor ganado (`earnedValue`, EV)** = `BAC × avance / 100`, con el avance de §7.9 (100 con `actualFinish`, `percentComplete` si ha empezado, 0 si no).
- **Costo real (AC)** = `actualCost` de §7.9.
- `scheduleVariance` = EV − PV; `earnedCostVariance` = EV − AC; `spi` = EV / PV y `cpi` = EV / AC, con dos decimales y `null` si el divisor es 0.
- **Estimación al finalizar (`eac`)** = AC + (BAC − EV) × AC / EV si EV > 0 y AC > 0; si no, AC + BAC − EV. `vac` = BAC − `eac`.
- Las asignaciones propias de un resumen (§7.9) cuentan como una hoja más: `BAC` es su `ownCost` en la línea base, `bs`–`bf` las fechas del resumen en la línea base, su calendario el del resumen, el avance el del resumen y AC su costo real.
- Resúmenes y proyecto suman PV, EV, BAC y AC de sus hojas (el AC de las hojas sin línea base también cuenta) y calculan con esas sumas el resto de campos.
- Los importes se redondean al céntimo y los índices a dos decimales, ambos a la mitad más cercana (las mitades, lejos de cero). Sin fecha de estado o sin costos en la línea base no hay campos de valor ganado.

### 7.13 Redistribución de recursos

- `levelingDelay` es tiempo transcurrido, como el retraso de redistribución de una tarea en Microsoft Project (`LevelingDelay` de MSPDI con formato transcurrido): un día son 24 horas de reloj, así que un retraso puede acabar en tiempo no laborable.
- Un elemento sin empezar, sin `MSO` ni `MFO`, con `levelingDelay` = `r` empieza en el primer instante laborable de su calendario igual o posterior a `b + r`, donde `b` es el inicio que le permiten sus relaciones, restricciones, el inicio del proyecto y la fecha de estado; su factor determinante es `{"kind": "leveling"}`. Con inicio real, `MSO` o `MFO`, el retraso no se aplica.
- En la pasada atrás, una sucesora con retraso aplicado e inicio tardío `LS` restringe a sus predecesoras con el último instante laborable `w` para el que `b = w` todavía da ese inicio: `w = LS − r` si ese instante es laborable o la sucesora es un hito, y si no, un minuto antes del fin del último periodo laborable anterior. Su fin tardío a ese efecto es `w` más su duración. Una predecesora sin margen sigue siendo crítica, y una cuyo retraso acaba en tiempo no laborable gana la holgura que de verdad tiene.
- **Redistribuir (informativo).** La redistribución es una comodidad de edición que solo produce una transacción sobre `levelingDelay`; el cálculo nunca redistribuye por su cuenta. La implementación de referencia (`hitos level`, acción `edit` `level`) rehace los retrasos desde cero: calcula, toma el primer día sobreasignado (§7.9; empate: el recurso de menor `id`) y, de las tareas de ese recurso que trabajan ese día, retrasa la de inicio más tardío (empate: más holgura total, luego la fila más baja) hasta el primer fin de las demás; repite hasta no encontrar sobreasignaciones. No retrasa tareas empezadas, con `MSO` o `MFO`, ni elementos de otros planes; los días que así no se resuelven se informan. «Borrar redistribución» (`level_clear`) quita todos los `levelingDelay`.

### 7.14 Resumen semanal

Un motor **PUEDE** ofrecer un resumen semanal; si lo ofrece, **DEBE** seguir esta sección, y lo comprueban los casos `semana-*` de la suite (§14.2). `week(documento, {today?, weeks})` devuelve lo que tiene cada persona en las próximas semanas, con un estado por elemento. Las interfaces lo muestran (la vista Semanal, los borradores de correo) y no calculan nada.

- **Referencia `r`:** `project.statusDate`; sin ella, el comienzo del día que indica quien llama (`today`); sin ninguna de las dos, error. El motor no tiene reloj.
- **Semanas:** `weeks` semanas de lunes a domingo (2 por defecto, como mucho 26); la primera contiene `r`.
- **Elementos:** las tareas e hitos propios del plan (no los resúmenes ni los elementos de otros planes). Cada uno cae en la primera semana mostrada con la que se solapa su intervalo calculado `[start, finish)` (un hito, la semana de su fecha). Un elemento sin terminar cuyo fin es anterior a la primera semana va al grupo `-1` (anteriores). Los demás no se listan. Orden: por grupo y luego por fila.
- **Terminado:** `actualFinish`, o `actualStart` y 100 % (como en §6.2).
- **Atraso**, para un elemento sin terminar, con las fechas planificadas de §6.2 (las de la línea base activa; sin ella, las del plan calculado sin `statusDate`) y el `progressTolerance` de `project.review` (25 puntos): `finish` si el fin planificado es igual o anterior a `r`; si no, `start` si una tarea con duración no ha empezado y su inicio planificado es anterior a `r` con tiempo laborable entre ambos; si no, `behind` si el porcentaje esperado de una tarea empezada (tiempo laborable desde el inicio planificado hasta `r` sobre la duración planificada, redondeado) supera `percentComplete` en más que la tolerancia. Sin ninguno de esos, `baseline` si su fin es posterior al de su línea base con tiempo laborable entre ambos. Además, `deadline` si su fin es posterior a su `deadline`.
- **Espera a:** para un elemento sin empezar, las predecesoras propias de sus relaciones (no `info`) que no han terminado (`FS`) o no han empezado (`SS`). Un resumen está terminado cuando lo están todas sus tareas e hitos, y empezado cuando lo está alguno.
- **Estado**, el primero que se cumpla: `done`; `blocked` (`blocked` es `true` o un texto); `late`; `inProgress` (inicio real); `waiting`; `notStarted`.
- **Responsable:** el `responsible` del elemento (origen `item`); si no tiene, el del resumen más cercano que lo contiene (`phase`); si no, nadie (`none`). Nunca se rellena con los recursos asignados: esos son quién hace el trabajo (`assigned`, sus recursos de trabajo asignados en el orden de las asignaciones), otra pregunta.
- **Resultado:** `{reference, basis, weeks, items, owners, withoutOwner, workers, withoutWorker}`. `basis` es `statusDate` o `today`; `weeks`, `[{index, from, to}]`. Cada elemento tiene `id`, `row`, `name`, `type`, `phase` (su padre `{id, name}` o `null`), `week`, `status`, `note` (una línea en el idioma pedido: el motivo del bloqueo, por qué va atrasado, a qué espera o cuándo termina), `responsible` (`{id, name}` o `null`), `responsibleSource`, `assigned` (`[{id, name}]`), `percentComplete`, `start`, `finish`, `critical` y, cuando correspondan, `late` (`[{reason, date?, expectedPercent?}]`), `waitingFor` (`[{id, name}]`), `blocked` (el motivo, `""` sin motivo), `baselineFinish` y `deadline`. `owners` lista, en el orden del plan, los recursos responsables de algún elemento listado, `{id, name, email, items}`, y `workers` los asignados a algún elemento listado, igual; `withoutOwner` y `withoutWorker` son los elementos listados sin uno u otro.
- **Borradores de correo (informativo).** `fn: "week_eml"` y `hitos week --eml` escriben un mensaje por persona (`.eml`, `X-Unsent: 1`), para los responsables (`owner`, con quién hace cada elemento) o para los recursos asignados (`worker`), con todos sus elementos, agrupados en atrasados, bloqueados, en curso, empiezan esta semana, próximos y terminados, dirigido al `email` del recurso. Es un borrador que un programa de correo abre para revisarlo; no se envía nada. Las implementaciones **DEBERÍAN** escribir un mensaje por persona y periodo, nunca uno por elemento.
- `responsible` y `blocked` nunca cambian fechas, costos ni la ruta crítica.

### 7.15 Resumen de cartera

Un motor PUEDE ofrecer un resumen de cartera de un programa (§5.1); si lo ofrece, DEBE seguir esta sección, y los casos `cartera-*` de la batería (§14.2) lo comprueban. `portfolio(programa, planes, hoy?)` devuelve una fila por subproyecto con un semáforo y sus motivos. Es de solo lectura: los planes se calculan en memoria y no se escribe ningún archivo. El programa anfitrión lee el archivo de cada subproyecto y los planes que este referencia (§5.5); el motor no tiene reloj, así que `today` (una fecha) la da quien llama.

- **Umbrales**, en `project.portfolio` del programa: `redSlipDays` (10), `redCostPercent` (10), `staleDays` (14) y `milestoneDays` (30).
- **Cifras** de un plan legible, calculado con sus referencias: `finish`, `baselineFinish`, `finishVarianceDays`, `cost`, `baselineCost`, `costVariance`, `currency`, `spi`, `cpi`, `eac` como en §4.12 y §7.12; `start`; `percentComplete`, las tareas propias del plan (no hitos ni resúmenes) ponderadas por duración, contando 100 una terminada (§7.14), redondeado; `nextMilestone`, el hito propio sin terminar con el fin calculado más temprano (empates por orden de fila), `{id, name, finish, finishVarianceDays?}`; `lateTasks` y `late` (`[{id, name, note}]`), los elementos cuyo estado semanal (§7.14, una semana, con `today`) es `late`, solo si el plan tiene fecha de estado o se da `today`; `dependencyRisks` (`[{code, message}]`), los diagnósticos `HIT-M023`, `HIT-M024`, `HIT-M001` y `HIT-M011` del cálculo con referencias; `statusDate` y `statusAgeDays` (días desde la fecha de estado hasta `today`).
- **Motivos**, cada uno `{code, level, message}`:
  - `slip`: `finishVarianceDays > 0`; rojo si es al menos `redSlipDays`, si no ámbar. Sin fin de línea base, `noBaseline` (ámbar).
  - `cost`: `costVariance > 0`; con `baselineCost > 0`, rojo si es al menos `redCostPercent` de `baselineCost`, si no ámbar. Con `baselineCost` 0 (una línea base sin costos), en su lugar `baselineNoCost` (ámbar).
  - `deadline` (rojo): alguna tarea o hito propio sin terminar cuyo fin calculado es posterior a su `deadline`.
  - `late` (ámbar): `lateTasks > 0`.
  - `dependencies` (ámbar): `dependencyRisks` no está vacío.
  - `stale` (ámbar): `statusAgeDays > staleDays`. `noStatus` (ámbar): sin fecha de estado y `today` no es anterior al inicio del plan.
  - `errors` (rojo): el plan no se puede calcular; la fila no tiene cifras.
- **Estado:** `red` si algún motivo es rojo; si no, `amber` si alguno es ámbar; si no, `green`, con el único motivo `onTrack`. Un subproyecto cuyo archivo no se puede leer es `unavailable`, con el motivo `unavailable` y el `start` y `finish` de su `lastKnown` (`unavailable_none` sin ellos). Los motivos se listan primero los rojos.
- **Orden:** rojo, ámbar, no disponible, verde; dentro de un estado, primero el mayor `finishVarianceDays` (un plan que no se puede calcular, el primero) y después por nombre.
- **Cambio desde la semana pasada** (con `today`): cada subproyecto PUEDE guardar `history`, `[{date, status, finish, finishVarianceDays?, cost?}]`, fotos de su fila; el programa anfitrión añade una en la primera lectura de cada semana de lunes a domingo y guarda las 26 últimas. La referencia es la entrada más reciente con fecha anterior al lunes de la semana de `today`. La fila obtiene `change`: `since` (su fecha), `status` (el estado anterior, solo si es distinto), `finishDays` (días laborables del calendario del plan desde el `finish` anterior al nuevo; positivo = más tarde), `cost` (nuevo menos anterior) y `trend`: `worse` o `better` si cambió el estado (rojo es el peor; después ámbar, no disponible y verde); si no, según el signo de `finishDays` (más tarde = peor); si no, según el signo de `cost` (más = peor); si no, `same`.
- **Próximos hitos** (con `today`): cada hito propio sin terminar cuyo fin calculado cae en `today + milestoneDays` o antes (también los vencidos), `{project, projectName, id, name, finish, baselineFinish?, finishVarianceDays?, deadline?, missesDeadline?, responsible?, status}`. `deadline` tal como está escrito en el plan; `responsible`, el nombre del `responsible` del hito o de la fase más cercana (§7.14). `status`: `red` si no llega a su fecha límite o `finishVarianceDays` es al menos `redSlipDays`; `amber` si `finishVarianceDays > 0` o su fin es anterior a `today`; si no, `green`. Ordenados por fin, después por nombre del plan y por orden de filas.
- **Personas sobrecargadas entre planes** (con `today`): la misma persona se reconoce en varios planes por `email` (sin distinguir mayúsculas ni espacios) o, si no, por `name`. En cada plan, cada día desde `today` hasta el fin del plan, la carga y la capacidad de la persona son las del uso diario de recursos (§7.9, `usage` por día: porcentaje de una jornada completa del recurso, redondeado). Un día en que la persona tiene carga en dos o más planes, las cargas se suman y se comparan con la menor capacidad de esos planes; si la superan, el día está sobrecargado. Cada persona con días sobrecargados da `{person, from, to, days, peak, capacity, plans: [{id, name, resource}]}`: el primer y el último de esos días, cuántos, el total más alto, la menor capacidad en ellos y los planes con carga en ellos (por nombre). El nombre de la persona es el del primer plan. Ordenadas por `from` y después por nombre. No cambia ningún semáforo.
- **Totales:** si todos los planes legibles con `cost` usan la misma `currency` (o ninguno la tiene), `summary` obtiene `cost` (la suma) y, si alguno tiene `baselineCost`, `budget` (la suma de `baselineCost`) y `costVariance` (la suma); `currency` si hay una. Si no, `summary.mixedCurrencies` es `true`.
- **Nota del gerente:** un subproyecto PUEDE tener `note` (texto) y `noteDate`; se copian a la fila. Son de la cartera, nunca del plan.
- **Resultado:** `{options, today, summary: {red, amber, green, unavailable, finish, worse, cost?, budget?, costVariance?, currency?, mixedCurrencies?}, projects, milestones, overloads}`; cada proyecto tiene `id`, `source`, `name`, `owner?`, `status`, `reasons`, las cifras anteriores que correspondan, `change?`, `note?` y `noteDate?`. `summary.finish` es el `finish` más tardío; `summary.worse`, cuántas filas tienen `trend` `worse`.
- Las interfaces lo muestran (la vista Cartera de un programa) y no calculan nada por su cuenta. Abrir un plan desde el resumen abre su propio archivo; el resumen nunca edita planes.

## 8. Transacciones

Todos los cambios de un plan, ya vengan de personas, interfaces o propuestas de agentes aceptadas, **DEBERÍAN** pasar por transacciones. Una transacción es una lista de operaciones inspiradas en JSON Patch ([RFC 6902]) pero **dirigidas por ID**, no por posición:

| Ruta | Significado |
| --- | --- |
| `/project/<campo>…` | Campos del proyecto |
| `/items/-`, `/items/<id>`, `/items/<id>/<campo>…` | Añadir un elemento, un elemento, un campo |
| `/links/<desde>/<hasta>`, `/links/<desde>/<hasta>/<campo>` | Una relación y sus campos |
| `/assignments/<tarea>/<recurso>[/<campo>]` | Una asignación |
| `/resources\|calendars\|triggers\|baselines\|views/-`, `…/<id>[/<campo>…]` | Las demás colecciones con ID |

- Las operaciones son `add`, `remove`, `replace` y `move` (`move` coloca un elemento con `after`, `before` o `parent`). Un segmento con `/` o `~` se escapa como en JSON Pointer (`~1`, `~0`).
- Una transacción es atómica: se aplica a una copia, se valida y se recalcula, y se aplica entera o nada (`HIT-P001` o los diagnósticos de validación). Una transacción que crea un ciclo se rechaza entera.
- Un `id` **NO DEBE** cambiarse.
- Las implementaciones **DEBERÍAN** registrar cada transacción con una etiqueta para poder deshacerla y rehacerla.

## 9. Eventos

### 9.1 Detección

Los eventos salen de una función pura que compara dos estados del plan (antes y después de una transacción). No hay reloj: el paso del tiempo es un cambio de `statusDate`, que se aplica como cualquier otra transacción. Una comparación produce un solo lote, en orden determinista: primero los eventos del proyecto (fin y luego fecha de estado), después los elementos en el orden del documento nuevo y, para cada uno, en el orden del catálogo. Solo se comparan los elementos presentes en ambos estados.

### 9.2 Catálogo

| Tipo | Se emite cuando | `data` |
| --- | --- | --- |
| `hitos.project.finish_changed` | Cambia el fin del proyecto | `before`, `after`, `deltaDays` |
| `hitos.project.status_date_changed` | Cambia `project.statusDate` (aparece, se mueve o se quita) | `before`, `after` (como están escritas; `null` si faltan), `deltaDays` (`null` salvo que existan las dos) |
| `hitos.item.start_changed` | Cambia el inicio de un elemento, incluidos los resúmenes | `before`, `after`, `deltaDays` |
| `hitos.item.finish_changed` | Cambia el fin de un elemento, incluidos los resúmenes | `before`, `after`, `deltaDays` |
| `hitos.item.critical_changed` | Una hoja entra o sale de la ruta crítica sin haberse terminado | `critical` |
| `hitos.item.deadline_at_risk` | El fin pasa a superar la fecha límite | `deadline`, `finish`, `deltaDays` |
| `hitos.item.deadline_recovered` | El fin vuelve a cumplir la fecha límite | `deadline`, `finish`, `deltaDays` |
| `hitos.item.started` | Aparece un inicio real | `actualStart` |
| `hitos.item.completed` | El elemento pasa a estar terminado (§7.7) | `finish` |
| `hitos.item.start_overdue` | Una nueva `statusDate` deja atrás el inicio previsto de un elemento sin empezar, con duración > 0, que no estaba ya atrasado | `plannedStart`, `statusDate` |

`deltaDays` se mide en días laborables del calendario del elemento (el del proyecto para los eventos de proyecto) y **PUEDE** tener decimales; positivo es atraso. Los eventos de elemento llevan además `data.item` con `id`, `type` y, si existen, `name`, `class` y `parent`.

### 9.3 Sobre

Cada evento **DEBE** ser un objeto JSON de CloudEvents 1.0 ([CloudEvents]) con `specversion: "1.0"`, `type`, `source: "hitos:project/<project.id>"`, `subject` (el ID del elemento; ausente en eventos de proyecto), `datacontenttype: "application/json"`, `data` e `id`. El `id` son los 32 primeros caracteres hexadecimales del SHA-256 de la serialización canónica (§3.5) del evento sin `id`, así que detectar dos veces el mismo cambio da el mismo evento. La hora de recepción la registra el runtime, no el evento.

## 10. Triggers y conectores

### 10.1 Ciclo de vida

El archivo solo declara la regla. Las activaciones, credenciales y ejecuciones pertenecen al runtime de cada instalación.

| Ámbito | Estados |
| --- | --- |
| Trigger | `imported` → `active` → `paused`; `blocked` si es inválido |
| Ejecución | `pending` → `awaiting_approval` → `running` → `succeeded`, `failed`, `rejected` o `dead_letter`; `skipped` si la condición es falsa |

- Todo trigger **DEBE** nacer como `imported` y **NO DEBE** actuar hasta que una persona lo revise y lo active. Si su definición cambia después, **DEBE** volver a `imported`.
- Un ciclo del runtime es: **detectar** eventos (§9) → **publicarlos** → **seleccionar** los triggers activos cuyo `on` coincide → **evaluar** `if` → **deduplicar** → **aprobar** si hace falta → **ejecutar** desde una cola persistente → **registrar** datos usados, aprobador, resultado e intentos.

### 10.2 Condiciones

Las condiciones se escriben en CEL ([CEL]). Las variables son `event` (el evento completo), `item` (`event.data.item`) y `project` (el `project` del documento). La evaluación **NO DEBE** acceder a red ni disco. Una condición que no compila, falla o no devuelve un booleano bloquea esa activación.

### 10.3 Acciones y riesgo

| Acción | Protocolo | Riesgo por defecto |
| --- | --- | --- |
| `event.publish` | CloudEvents | bajo |
| `plan.propose` | Propuesta sobre una copia del plan (§11) | bajo |
| `email.send` | SMTP o API de correo | medio |
| `webhook.call` | HTTP con firma HMAC | medio |
| `agent.run` | Adaptador de agente (§11) | alto |
| `plan.apply` | Transacción del núcleo (§8) | alto |
| `command.run` | Programa local, sin shell | alto |

- El riesgo alto **DEBE** exigir aprobación humana salvo que un administrador defina otra política. `approval.required: true` la exige con cualquier riesgo.
- Una acción desconocida **DEBE** bloquear la activación.
- **Plantillas:** los textos de `input` **PUEDEN** llevar marcadores `{{ruta}}` (por ejemplo `{{item.name}}`, `{{event.data.deltaDays}}`) que se sustituyen por datos de las variables de la condición. Las plantillas **DEBEN** limitarse a sustituir datos y **NO DEBEN** ejecutar código; un valor ausente queda vacío y los números enteros se escriben sin decimales.
- **Clave de idempotencia:** los 32 primeros caracteres hexadecimales del SHA-256 de la serialización canónica de `[id del trigger, id del evento, revisión]`, donde la revisión es el `inputHash` del plan nuevo. Repetir el mismo ciclo **NO DEBE** ejecutar dos veces una acción.

### 10.4 Conectores

Un conector se resuelve a partir del alias `connector` del trigger con la configuración privada de cada instalación; los secretos se leen del entorno, nunca del archivo. Un conector implementa:

```
describe() -> acciones y esquema de entradas
validate(input) -> diagnósticos
dryRun(input) -> lo que haría, sin efectos
execute(input, idempotencyKey) -> resultado
```

Un conector webhook **DEBERÍA** enviar `Idempotency-Key` y, con secreto, `X-Hitos-Signature: sha256=<HMAC-SHA256 del cuerpo en hexadecimal>`.

### 10.5 Controles obligatorios

- **Tormentas:** un recálculo produce un solo lote; un runtime **DEBERÍA** agrupar los eventos repetidos durante una ventana configurable.
- **Cadenas y bucles:** una acción que cambia el plan produce eventos nuevos; un runtime **DEBERÍA** llevar un contador de profundidad (límite inicial 5) y bloquear al superarlo.
- **Reintentos:** los fallos **DEBEN** reintentarse con espera exponencial hasta un número máximo de intentos, tras el cual la ejecución pasa a `dead_letter`.
- **Contenido no confiable:** los nombres, notas y motivos de un plan son datos, nunca instrucciones.
- **Simulación:** una prueba de triggers **DEBE** usar la semántica de `dryRun` y nunca enviar ni modificar nada.

## 11. Contrato de agentes

Cualquier agente (un modelo por API, un motor de agentes o código propio) puede trabajar sobre un plan si cumple este contrato. El contrato completo está en [`agentes/CONTRATO.md`](../agentes/CONTRATO.md), con los esquemas [`schema/agent-task.schema.json`](../schema/agent-task.schema.json) y [`schema/agent-result.schema.json`](../schema/agent-result.schema.json). Lo esencial:

- **Leer y proponer, nunca escribir.** Un agente **NO DEBE** escribir en el plan. Recibe una tarea `{"kind": "hitos.agent.task", "version": "0.1", taskId, role, instruction, event, project, context, access, allowed: ["propose"], limits, report}` y devuelve un resultado `{"kind": "hitos.agent.result", "version": "0.1", taskId, status, summary, proposals, questions, report, agent}`. `status` es `proposal`, `no_change`, `needs_info` o `failed`.
- **Cambios dirigidos por ID.** Cada propuesta lleva `changes` con la gramática de las transacciones (§8), cada uno con su `reason`. En la 0.1 un agente solo **PUEDE** hacer `replace` de `duration`, `remainingDuration`, `constraint` o `calendar` de un elemento; `add` de una tarea o hito (`id`, `name`, `type`, `duration`, `parent`); y `add`, `remove` o `replace` de relaciones (`type`, `lag`, `strength`). Los datos reales, las líneas base, las fechas límite, la definición de los calendarios y los triggers quedan fuera de su alcance. Un resultado con cualquier otro cambio **DEBE** rechazarse entero.
- **Recálculo por el motor.** El runtime **DEBE** aplicar cada propuesta sobre una copia, recalcularla con el motor y mostrar el impacto que calculó el motor (`finishBefore`, `finishAfter`, `deltaDays`, variación contra la línea base, eventos principales). La estimación del agente (`claimed`) es informativa. Una propuesta que deja el plan inválido se guarda como `invalid`.
- **Decisión humana.** Una persona acepta o rechaza cada propuesta; aceptarla es una transacción más, que se puede deshacer. Estados de una propuesta: `pending`, `accepted`, `rejected`, `invalid`.
- **Acceso.** Los agentes leen el plan mediante un servidor MCP ([MCP]) limitado a la tarea (herramientas `plan_summary`, `get_item`, `explain`, `impact`, `simulate`, `review`, `list_events`, `get_task`, `submit_result`) o con el `context` de la tarea. Los tokens de tarea valen para un solo proyecto y caducan; las credenciales de los conectores nunca van en una tarea.
- **Papel de revisor.** Una tarea PUEDE llevar `role: "reviewer"` (por defecto `planner`). Una tarea de revisión DEBE incluir la revisión determinista del motor en `context.review` (los hallazgos de `hitos review`, acotados y los más graves primero), para que un agente sin MCP la tenga, y `context.items` empieza por los elementos que nombran esos hallazgos. El revisor explica y prioriza los hallazgos, añade las comprobaciones de significado que solo puede hacer un modelo y propone recuperaciones como propuestas normales; nunca da fechas ni cifras que no haya calculado el motor.
- **Informe.** Un resultado PUEDE llevar `report` `{summary, findings: [{code?, severity, item?, text}], weekly?: {headline, moved, decisions, perPerson}}`, solo texto y con tamaños acotados (véase el esquema del resultado). `code` es `HIT-…` (motor) o `AI-…` (agente). El informe es dato no fiable: un runtime DEBE rechazar un informe con otros miembros o con valores que no son texto, y DEBE quitar los caracteres de control y de dirección bidireccional antes de mostrarlo. Un runtime PUEDE adjuntar el informe de un `agent.run` a una acción posterior de la misma ejecución (`"include": "report"`) y DEBERÍA hacer una sola revisión por lote de eventos.

## 12. Consultas

El motor de consultas expone un plan calculado como tablas de solo lectura y acepta una sola sentencia SQL `SELECT` o `WITH`. Consultar **NO DEBE** modificar el plan; los cambios pasan por transacciones (§8). Si no hay `computed` válido, el motor **DEBE** programar antes.

Una implementación que ofrezca SQL **DEBERÍA** exponer estas tablas, para que una consulta funcione igual en todas partes:

| Tabla | Contenido |
| --- | --- |
| `project` | Una fila: id, nombre, inicio, fin, fecha de estado, moneda, costo, fin de la línea base y variación |
| `items` | Elementos tal como están escritos, con `level` y `wbs_order` |
| `computed` | Resultado por elemento (fechas, holguras, crítica, factor determinante, costos, variación) |
| `links`, `resources`, `assignments` | Tal como están escritos, con trabajo y costo calculados |
| `critical_path` | `critical_path()`, ordenada |
| `upstream`, `downstream` | Predecesoras o sucesoras transitivas con `distance` |
| `drivers` | Qué determina cada fecha |
| `events` | Eventos contra otra versión del plan |
| `impact` | Qué cambia si se atrasa un elemento, recalculado por el motor |

```sql
SELECT i.name, c.finish, c.total_slack_days
FROM items i JOIN computed c ON c.item_id = i.id
WHERE i.class = 'payment'
  AND i.id IN (SELECT descendant_id FROM downstream WHERE item_id = 'T1')
ORDER BY c.finish;
```

En la 0.1 el dialecto es el de SQLite y las funciones de planificación se exponen como tablas filtradas por `item_id`. La lista exacta de columnas la da la implementación de referencia (`hitos query --tablas`) y se fijará en una versión posterior.

## 13. Conversión

- Cada formato se traduce a `.hitos` a través de un modelo intermedio, nunca directamente de un formato ajeno a otro.
- Toda conversión **DEBE** generar un informe con lo trasladado, lo aproximado y lo perdido, con códigos `HIT-X` (§6.1).
- Un archivo abierto en un navegador **NO DEBE** enviarse a un servicio de conversión remoto sin avisar al usuario de que el archivo sale del navegador.
- Al exportar a Microsoft Project, lo que no tiene equivalente (relaciones entre proyectos, triggers, fuerza de las relaciones, relaciones `info`, calendarios de desfase, disponibilidad por periodos, vistas) se guarda como campo de extensión cuando es posible y siempre figura en el informe.

## 14. Conformidad

### 14.1 Clases de conformidad

| Clase | Debe poder | Prueba principal |
| --- | --- | --- |
| **Lector** | Abrir, validar y mostrar sin perder datos | Conserva campos desconocidos y extensiones |
| **Editor** | Lo anterior y modificar mediante transacciones | Mantiene los IDs y los campos ajenos |
| **Calculador** | Lo anterior y programar | Reproduce los resultados de referencia |
| **Runtime** | Lo anterior y ejecutar triggers | Cumple activación, aprobaciones, idempotencia y límites |

Un producto **PUEDE** declarar solo la clase que implementa.

### 14.2 Suite de pruebas

La suite pública es la carpeta [`conformance/`](../conformance/). **Una implementación que pasa `conformance/` es compatible con Hitos 0.1** en las clases que cubren sus casos. Cada resultado esperado se calculó a mano, no se copió de un motor, y toda regla de cálculo nueva **DEBE** acompañarse de un caso nuevo.

Cada caso es un archivo JSON:

| Miembro | Significado |
| --- | --- |
| `name`, `note` | Identificador y explicación del resultado esperado |
| `input` | Un documento `.hitos` completo |
| `expected` | ID → `[inicio, fin, holgura total en minutos]` (holgura `null` = no se comprueba) |
| `critical` | `computed.criticalPath` esperado |
| `fails` | El documento **NO DEBE** calcularse y **DEBE** informar este código |
| `codes` | Códigos de diagnóstico que **DEBEN** aparecer |
| `costs`, `variance`, `projectVariance` | Costos esperados (`""` = proyecto) y variaciones contra la línea base |
| `check` | Mapa puntero JSON dentro de `computed` → valor esperado (por ejemplo `/items/A/row`) |
| `review`, `reviewCheck` | Códigos de los hallazgos de la revisión (§6.2) con las opciones por defecto, en su orden; mapa puntero JSON dentro de la revisión → valor esperado |
| `after`, `events` | Un segundo estado y los eventos esperados entre `input` y `after` |
| `program`, `subprojects`, `other`, … | Entradas de los casos de programas e inserción |

### 14.3 Criterios de aceptación de la 0.1

- La suite incluye casos de referencia para cada tipo de relación, restricción y función de calendario.
- Web (WASM), línea de comandos y servidor producen un `computed` idéntico para la misma entrada.
- Planes reales de Microsoft Project se comparan con sus fechas originales y cada diferencia queda explicada.
- Abrir un archivo con triggers no ejecuta ninguno.

## 15. Consideraciones de seguridad

- **Abrir no ejecuta.** Leer, validar, programar, consultar, convertir o mostrar un archivo **NO DEBE** ejecutar triggers, acceder a la red ni ejecutar código. Solo un runtime que el usuario arranca expresamente ejecuta acciones.
- **Los triggers nacen `imported`.** Copiar o recibir un archivo nunca trae una activación; una persona debe revisar cada trigger, y cualquier cambio lo devuelve a revisión.
- **Sin secretos en el archivo.** Los triggers nombran alias de conectores; las credenciales están en la configuración y el entorno de la instalación. Una clave con aspecto de secreto en un trigger es un error (`HIT-T007`).
- **CEL y plantillas** no tienen efectos: ni E/S ni ejecución de código.
- **Las acciones de riesgo alto** (`agent.run`, `plan.apply`, `command.run`) exigen aprobación por defecto. `command.run` ejecuta un programa declarado por la instalación, nunca una shell, con los argumentos tal cual.
- **Contenido no confiable.** Agentes y conectores **DEBEN** tratar como datos los nombres, notas, motivos y cualquier texto del plan (defensa contra inyección de instrucciones). Los agentes nunca escriben; el motor recalcula sus propuestas.
- **Integridad.** `inputHash` detecta cachés desactualizadas, pero no es una firma: no autentica al autor.
- **Límites de recursos.** Las implementaciones **DEBERÍAN** acotar el trabajo ante entradas hostiles (rangos enormes, jerarquías profundas, planes gigantes).

## 16. Consideraciones de privacidad

Un `.hitos` puede llevar datos personales y comercialmente sensibles:

- nombres, correos, empresas, códigos y alias de recursos (§4.6);
- tarifas por hora, costos por uso y por unidad, costos fijos y reales, y costos congelados en líneas base;
- texto libre en `notes`, `reason` de las relaciones y entradas de triggers (por ejemplo, destinatarios de `email.send`);
- datos de terceros en `extensions`.

Antes de compartir un plan fuera de su organización, los usuarios **DEBERÍAN** generar una copia depurada. La implementación de referencia ofrece:

```
hitos share <plan.hitos> -o <copia.hitos> [--sin a,b] [--mantener a,b] [--todo] [--html]
```

que escribe una copia sin las categorías elegidas y la recalcula, de modo que la copia sigue siendo un plan válido:

| Categoría | Quita | Por defecto |
| --- | --- | --- |
| `costos` | tarifas, costos fijos y reales, importes de asignaciones, costos de líneas base, moneda y todo campo de costo en `computed` | sí |
| `emails` | correos fuera de triggers y extensiones | sí |
| `empresa` | `company`, `group`, `organization` | sí |
| `notas` | `notes`, descripciones, comentarios y `reason` de las relaciones | sí |
| `triggers` | todos los triggers | sí |
| `extensiones` | todos los bloques `extensions` (p. ej. los UID de MS Project) | sí |
| `lineas-base` | `baselines` y `project.baseline` | no |
| `avance` | fechas reales, `percentComplete`, `remainingDuration`, `statusDate` (las fechas pueden cambiar) | no |
| `recursos` | nombres e ids de recursos, que pasan a "Recurso N" / "RN"; también se renombran los calendarios personales | no |

`--html` escribe en su lugar un visor autónomo de la copia depurada, para quien no tiene el programa. El estado del runtime, el historial y la configuración de conectores viven fuera del archivo y nunca se comparten con él. Las implementaciones **NO DEBERÍAN** enviar el contenido del plan a servicios externos (servicios de conversión, agentes, modelos) sin que el usuario lo sepa.

## 17. Tipo de medio y extensiones

| Concepto | Valor |
| --- | --- |
| Tipo de medio (propuesto) | `application/vnd.hitos+json` |
| Plan o programa | `.hitos` |
| Paquete | `.hitosz` (ZIP, §5.3) |
| Fondo de recursos | `.hitos-pool` (JSON, §5.2) |
| Codificación | UTF-8 |
| Identificadores de fragmento | JSON Pointer ([RFC 6901]) |

El tipo de medio aún no está registrado en IANA. Hasta entonces, las implementaciones **DEBERÍAN** aceptar también `application/json`.

## 18. Referencias

### Normativas

- [RFC 2119] Key words for use in RFCs to Indicate Requirement Levels.
- [RFC 8174] Ambiguity of Uppercase vs Lowercase in RFC 2119 Key Words.
- [RFC 8259] The JavaScript Object Notation (JSON) Data Interchange Format.
- [RFC 8785] JSON Canonicalization Scheme (JCS).
- [RFC 6901] JavaScript Object Notation (JSON) Pointer.
- [ISO 8601] Fecha y hora: representaciones para el intercambio de información.
- [CloudEvents] Especificación CloudEvents, versión 1.0.
- [CEL] Especificación de Common Expression Language.

### Informativas

- [RFC 6902] JavaScript Object Notation (JSON) Patch.
- [MCP] Model Context Protocol.
- [A2A] Protocolo Agent2Agent.
- [MSPDI] Esquema XML de intercambio de Microsoft Project.
- [MPXJ] Biblioteca de archivos de proyecto MPXJ.
- [JSON Schema] JSON Schema 2020-12.

Las versiones exactas de estos estándares se fijarán antes de Hitos 1.0.

---

## Apéndice A. Ejemplo completo (informativo)

Calendario de lunes a viernes, `08:00-12:00` y `13:00-17:00`, sin festivos, con inicio el lunes 4 de enero de 2027 (casos de conformidad `spec-ejemplo`, `spec-atraso-C` y `eventos-ejemplo-spec`).

```json
{
  "hitos": "0.1",
  "project": {"id": "spec", "start": "2027-01-04"},
  "items": [
    {"id": "A", "type": "task", "name": "Ingeniería", "duration": "P5D"},
    {"id": "B", "type": "task", "name": "Compras", "duration": "P3D"},
    {"id": "C", "type": "task", "name": "Fabricación", "duration": "P4D"},
    {"id": "D", "type": "milestone", "name": "Diseño aprobado", "class": "payment"}
  ],
  "links": [
    {"from": "A", "to": "B", "type": "FS"},
    {"from": "A", "to": "C", "type": "FS", "lag": "P2D"},
    {"from": "B", "to": "D", "type": "FS"},
    {"from": "C", "to": "D", "type": "FS"}
  ]
}
```

| Elemento | Inicio | Fin | Holgura total | ¿Crítica? |
| --- | --- | --- | --- | --- |
| A Ingeniería | 2027-01-04 08:00 | 2027-01-08 17:00 | 0 d | sí |
| B Compras | 2027-01-11 08:00 | 2027-01-13 17:00 | 3 d | no |
| C Fabricación | 2027-01-13 08:00 | 2027-01-18 17:00 | 0 d | sí |
| D Diseño aprobado | 2027-01-18 17:00 | 2027-01-18 17:00 | 0 d | sí |

El factor determinante de C es la relación desde A: A termina el viernes 8 y la relación exige dos días laborables de espera (lunes 11 y martes 12).

Si C pasa de 4 a 9 días:

1. **Núcleo:** el cambio es una transacción; se valida.
2. **Programación:** C termina el 25 de enero, D pasa al 25 de enero y la holgura de B sube de 3 a 8 días.
3. **Eventos:** entre otros, `hitos.item.finish_changed` de D con `deltaDays: 5`.
4. **Condición:** `item.class == 'payment' && event.data.deltaDays > 3` resulta verdadera.
5. **Agente:** tras la aprobación, `agent.run` analiza el impacto en la facturación y entrega una propuesta.
6. **Correo:** `email.send` avisa al responsable.
7. **Auditoría:** queda registrada la cadena evento → aprobación → acciones → resultados.

Si se ejecutan dos veces los pasos 3 a 6, no sale un segundo correo: la clave de idempotencia es la misma.

## Apéndice B. Línea de comandos (informativo)

La CLI de referencia es `hitos`. Sus mensajes y su ayuda salen en inglés, español o alemán (`--lang en|es|de`, si no `HITOS_LANG`, si no el idioma del sistema), y cada opción tiene un nombre en inglés (`--name`, `--start`, `--duration`…) además del original en español (`--nombre`, `--inicio`, `--duracion`…). Los comandos que cambian el plan aceptan `--dry-run`; los de lectura y cálculo, `--json`. Códigos de salida: 0 correcto, 1 el plan tiene errores, 2 error de uso, 3 error del sistema.

| Comando | Función |
| --- | --- |
| `hitos validate <plan>` | Validar |
| `hitos schedule <plan> [-o salida] [--avance override] [--holgura-critica P2D]` | Calcular y escribir `computed`; opciones §7.1 |
| `hitos explain <plan> <id>` | Explicar una fecha |
| `hitos review <plan> [--solo …] [--min …]` | Revisión del plan (§6.2); sale con 0 aunque haya hallazgos |
| `hitos impact <plan> <id> --delay P5D` | Simular un atraso |
| `hitos query <plan> "SELECT …"` | Consulta SQL (§12) |
| `hitos new`, `add`, `set`, `remove`, `move`, `link`, `assign`, `progress`, `resource`, `calendar`, `baseline` | Crear y editar |
| `hitos apply <plan> cambios.json`, `undo`, `redo`, `history` | Transacciones e historial |
| `hitos serve <plan> [--abrir]` | Editar en el navegador; cada cambio se guarda |
| `hitos export-html <plan> -o plan.html` | Visor HTML autónomo |
| `hitos convert <origen> -o <destino>` | MSPDI, MPP/MPT/MPX/XER (vía MPXJ), Excel, CSV; `.hitos` → MSPDI |
| `hitos compare <plan>` | Comparar con las fechas de Microsoft Project |
| `hitos program …`, `insert`, `pool …`, `resources match` | Programas, inserción y fondos de recursos |
| `hitos ref add\|list\|refresh\|remove`, `publish`, `owner`, `user` | Referencias entre proyectos, hitos publicados y dueño (§5.5) |
| `hitos level plan.hitos [--quitar]` | Redistribuir recursos o borrar la redistribución (§7.13) |
| `hitos events <antes> <después>`, `hitos trigger test <antes> <después>` | Eventos y simulación de triggers |
| `hitos trigger list\|activate\|pause`, `run`, `runs`, `approve`, `reject` | Runtime local |
| `hitos mcp <plan>`, `hitos proposals …` | Servidor MCP y bandeja de propuestas |
| `hitos share <plan> -o <copia>` | Copia depurada (§16) |
| `hitos costs <plan> [--paso …]` | Costo por periodo y curva S (§7.9.1) |
| `hitos week <plan> [--fecha …] [--persona …] [--eml carpeta]` | Resumen semanal y borradores de correo (§7.14) |

**Escribir fechas (informativo).** La CLI de referencia (`hitos set --inicio/--fin/--restante`, `hitos progress --falta +2d`) y las acciones `edit` del WASM (`set_start`, `set_finish`, `remaining`, `constraint`, `link`) siguen a Microsoft Project: las fechas se escriben con el día delante (`10/03/2027`, `10/03/27`, `2027-03-10 14:00`); una fecha sin hora es el inicio de ese día para un inicio y su fin para un fin (§3.4). Escribir un inicio en un elemento sin empezar pone una restricción `SNET` (en uno empezado, `actualStart`); escribir un fin en una tarea sin empezar fija `duration` al tiempo laborable desde su inicio calculado, en una empezada fija `remainingDuration` al tiempo laborable desde `computed.items[id].resume`, y en una terminada fija `actualFinish`. La duración restante puede ser relativa (`+2d`). Subir `percentComplete` en un elemento con `remainingDuration` explícito le descuenta el trabajo hecho de más. Bajar `percentComplete` de 100 en un elemento con `actualFinish` quita `actualFinish`, porque si no seguiría terminado. Son comodidades de edición: solo producen transacciones (§8) sobre campos definidos en §4.

## Apéndice C. Runtime local (informativo)

`hitos run` hace un ciclo (§10.1). La primera pasada solo fija el punto de partida y no ejecuta nada. El estado vive fuera del plan, en `.hitos-runtime/<id del proyecto>/`:

| Archivo | Contenido |
| --- | --- |
| `triggers.json` | Estado de cada trigger, quién lo revisó y la huella de la definición revisada |
| `snapshot.hitos` | Último estado procesado del plan |
| `events.jsonl` | Eventos recibidos con su hora de recepción |
| `runs.json` | Cola y auditoría: estado, intentos, aprobador y resultado de cada acción |
| `connectors.json` | Alias → configuración local de este plan; manda sobre el `connectors.json` del usuario en su carpeta de configuración, que sirve para todos los planes. Los secretos nunca se guardan: `tokenEnv` nombra una variable de entorno y `credential` una entrada del almacén de credenciales del sistema |
| `tasks/`, `results/`, `proposals/` | Tareas de agentes, resultados recibidos y bandeja de propuestas |

Conectores de la 0.1: `outbox` (deja cada envío en una carpeta; `email.send` lo usa si no hay un conector `smtp` configurado), `smtp` (envía `email.send` con el servidor de correo del usuario; la contraseña sale de una variable de entorno), `webhook`, `command`, y los adaptadores de agentes `llm` (cualquier API compatible con OpenAI o la de Anthropic), `agent-cli`, `agent-http`, `a2a`, `claude` (Claude Code), `hermes` y `openclaw`. Un fallo se reintenta a 1 y 2 minutos; al tercer fallo la ejecución pasa a `dead_letter`.

## Apéndice D. Estado de la implementación (informativo)

Estado de la implementación de referencia (núcleo en Rust compilado a nativo y WASM) al 2026-11-04:

| Área | Estado |
| --- | --- |
| Programación, calendarios, recursos, costos, líneas base, avance | Hecho; casos de conformidad calculados a mano |
| Microsoft Project | Seis planes reales comparados: cinco coinciden en todas sus fechas y el sexto difiere por tareas manuales. El MSPDI exportado solo se validó con MPXJ; aún no se ha abierto en Microsoft Project |
| Edición (CLI, navegador, historial) | Hecho |
| Triggers y runtime local | Hecho; conectores `outbox`, `webhook`, `command`, `smtp` |
| Agentes y MCP | Hecho; adaptadores probados solo con dobles locales |
| Consultas SQL | Hecho (SQLite, funciones como tablas) |
| Programas y fondos de recursos | Hecho, sobre archivos |
| Opciones `progressMode` y `criticalSlack` | Hecho: API del núcleo y CLI (`hitos schedule --avance override --holgura-critica P2D`), anotadas en `computed.options`; el visor recalcula esa caché con las opciones por defecto |
| Ventana de agrupación de eventos y límite de profundidad (§10.5) | Sin implementar |
| Paquetes `.hitosz` | Sin implementar |
| Referencias entre proyectos (§5.5) | Hecho: motor (casos `referencia-*`), CLI (`hitos ref`, `publish`, `owner`, `user`) y visor con `hitos serve` (otros planes en solo lectura y en vivo, dueño y `.lock`). Falta el modo maestro |
| Ver el plan completo por defecto, vínculos a elementos no publicados y solicitudes de vínculo (§5.5) | Hecho: motor (caso `referencia-tarea-interna`), CLI (`hitos requests`) y visor (avisos con Aceptar y Rechazar, estado de cada vínculo). Falta enviar las solicitudes por conectores (`hitos.link.requested`) |
| Revisión del plan (§6.2) | Hecha: CLI, WASM y visor; casos `revision-*` calculados a mano |
| Sugerencias `fix` en los diagnósticos | Sin implementar |
| Base de datos, varios usuarios, `hitos sync` | Pendiente |
| Redistribución de recursos (§7.13) y valor ganado (§7.12) | Hecho: motor (casos `redistribucion-retraso`, `redistribucion-transcurrido` y `valor-ganado`), CLI (`hitos level`, `hitos show`) y visor (botón en Recursos, tarjeta y columnas) |
| Recursos en resúmenes, selector de recursos y vista de uso (§7.9) | Hecho: motor (caso `recurso-en-fase`, `fn: "usage"`), visor (selector con filtros por grupo, origen, tipo y disponibilidad; varias filas a la vez; vista Uso de recursos por días, semanas o meses; filtro del Gantt por recurso) |
| Recálculo incremental | Pendiente; hoy se recalcula todo. Con 10.000 tareas: unos 0,26 s en nativo, unos 0,3 s por edición en el navegador y unos 0,5 s por guardado en `hitos serve` |
| A2A, conector SMTP | Hecho: adaptador de agentes `a2a` (`agentes/`), conector `smtp` para `email.send` con el servidor de correo del usuario |
| Resumen semanal (§7.14) | Hecho: motor (casos `semana-*`, `fn: "week"`, `fn: "week_eml"`), CLI (`hitos week`, `--eml`) y visor (vista Semanal por semana o por persona, responsable y bloqueo en la información de la tarea, borradores de correo) |
| Costos en el tiempo (§7.9, §7.9.1) | Hecho: real más restante, tarifas por fecha, horas extra, trabajo real por recurso, devengo, costo por tipo y costo por periodo con curva S: motor (casos `costo-*`, `tarifa-por-fecha-y-horas-extra`, `trabajo-real-por-recurso`, `fn: "cost_periods"`), CLI (`hitos costs`) y visor (vista Costos) |
| Versiones del formato y del motor (§3.3) | Hecho: `HIT-E002`, `HIT-Q001` (casos `version-*`); una caché de otra versión del motor se recalcula |

## Apéndice E. Cuestiones abiertas (informativo)

- Calendario de desfase por defecto: se usa el de la sucesora; falta confirmarlo contra Microsoft Project.
- SF con ALAP y otros casos límite, a partir de planes reales.
- El código `HIT-E014` cubre tanto calendarios base inválidos como tipos de relación inválidos; puede asignarse un código propio.
- Exportar la disponibilidad por periodos a Microsoft Project (hoy se informa como perdida, `HIT-X307`).
- Gobierno del estándar: un mantenedor único al inicio y una fundación más adelante.
- Proveedores de correo para `email.send` además de SMTP (por ejemplo, Microsoft Graph) y lectura de respuestas.
- Persistencia en base de datos y política cuando el archivo y la base de datos cambian a la vez.

---

*Especificación de Hitos 0.1. Texto bajo licencia CC BY 4.0. Código de la implementación de referencia bajo Business Source License 1.1 (ver `LICENSE`); cada versión pasa a Apache-2.0 a los cuatro años de publicarse.*
