# Guía de uso de Hitos

*[English](user-guide.md) · Español · [Deutsch](benutzerhandbuch.md)*

Hitos lleva un proyecto de principio a fin: crear el plan, vincular tareas, asignar recursos y costos, fijar la línea base, actualizar el avance y reaccionar a los atrasos. Cada cambio se guarda en el archivo `.hitos` y se puede deshacer.

Requisitos: el programa `hitos` (se compila con `cargo build --release`, queda en `target/release/hitos.exe`) y, para editar en el navegador, `dist/hitos.wasm` (`bash scripts/build-wasm.sh`).

**Sin comandos.** Haz doble clic en `hitos.exe` (o escribe `hitos inicio`): se abre en el navegador una pantalla con **Plan nuevo** (nombre, inicio y horario), **Mis planes** e **Importar de MS Project** (un XML guardado desde MS Project). Los planes quedan en `Documentos\Hitos`, cada cambio se guarda solo y el botón **Mis planes** del plan vuelve a esa pantalla. Para salir, cierra la ventana negra. `hitos.wasm` tiene que estar junto a `hitos.exe`.

## 1. Crear un proyecto

```
hitos new cocina.hitos --nombre "Reforma de cocina" --inicio 2027-03-01 --moneda EUR
hitos new planta.hitos --nombre "Planta Sur" --inicio 2027-05-03 --desde plantillas/planta.hitos
```

- `--calendario` admite `lun-vie-8-17` (por defecto), `lun-vie-7-16`, `lun-sab-8-17` y `24x7`.
- `--desde` copia una plantilla y desplaza sus fechas al nuevo inicio, sin avance ni líneas base.

## 2. Tareas, hitos y fases

```
hitos add cocina.hitos resumen "Obra"
hitos add cocina.hitos tarea "Demolición" --duracion 2d --bajo F1
hitos add cocina.hitos tarea "Fontanería" --duracion 3d --bajo F1 --pred "T1"
hitos add cocina.hitos hito "Cocina terminada" --pred "T4" --clase payment --fecha-limite 2027-03-12
hitos set cocina.hitos T2 --duracion 4d --nombre "Fontanería y desagües"
hitos indent cocina.hitos T5        hitos outdent cocina.hitos T5
hitos move cocina.hitos T3 --despues T1
hitos remove cocina.hitos T6        hitos remove cocina.hitos F2 --cascada
hitos show cocina.hitos --nivel 2 --costos
```

- Los IDs se asignan solos: `F1, F2…` para resúmenes, `T1, T2…` para tareas y `M1…` para hitos. Con `--id` eliges uno.
- Las duraciones se escriben como en los planificadores profesionales: `3d`, `3 días`, `4h`, `90m`, `2sem`, `0,5d`.
- Sangrar una tarea debajo de otra convierte la de arriba en resumen, como en los planificadores profesionales.
- `--duracion +2d` o `-1d` suma o resta a la duración actual.

### Escribir fechas de inicio y fin (como en los planificadores profesionales)

```
hitos set cocina.hitos T5 --inicio 10/03/2027          # no empezará antes del 10/03 (restricción SNET)
hitos set cocina.hitos T5 --inicio -                    # quita la restricción: vuelve a "lo antes posible"
hitos set cocina.hitos T5 --fin 12/03/2027              # la duración pasa a ser lo que hay hasta el 12/03
hitos set cocina.hitos T5 --restriccion "MSO 10/03/2027 14:00"
```

- **Fechas:** día antes que mes: `10/03/2027`, `10/03/27`, `2027-03-10`, `10 mar 2027`, con hora opcional (`10/03/2027 14:00`). Sin hora, un inicio es el primer minuto laborable de ese día y un fin, el último.
- **Escribir un inicio** en una tarea sin empezar le pone «No comenzar antes del» (SNET) en esa fecha, igual que los planificadores profesionales; la tarea se mueve y sus sucesoras con ella. Si la tarea ya empezó, cambia su inicio real. Si tenía otra restricción (p. ej. MSO), se reemplaza y se avisa.
- **Inicio del proyecto:** para mover todo el plan (por ejemplo, porque se retrasa la firma), cambia el campo «Inicio del proyecto» de la barra del visor, o `project.start` en el archivo. Todo lo que no tiene predecesoras ni restricción empieza ahí y el resto se mueve con ello, sin poner restricciones en las tareas.
- **Escribir un fin** en una tarea sin empezar cambia su duración; en una empezada, cambia lo que falta (la duración restante, contada desde donde se reanuda el trabajo); en una terminada, su fin real.
- **Restricciones:** `SNET` no comenzar antes del, `SNLT` no comenzar después del, `FNET` no finalizar antes del, `FNLT` no finalizar después del, `MSO` debe comenzar el, `MFO` debe finalizar el, `ALAP` lo más tarde posible. También se aceptan los nombres en español (`no comenzar antes del 10/03/2027`). Las predecesoras siguen mandando sobre SNET: si una tarea no puede empezar en la fecha escrita, el visor lo explica.

## 3. Vincular tareas (varias predecesoras)

La columna de predecesoras usa la sintaxis de MS Project: tipo (`FS`, `SS`, `FF`, `SF`) y desfase pegados al ID, separados por `;`.

```
hitos set cocina.hitos T4 --pred "T2; T3FF+1d; T1SS+50%"
hitos link cocina.hitos T1 T4 --tipo SS --desfase 2d
hitos unlink cocina.hitos T1 T4
```

- Sin tipo, la relación es `FS`. Un número es un **número de fila** (`5` es la quinta fila, en el orden del esquema: cada fase seguida de lo que contiene), el mismo que muestra la columna «#» del visor; los IDs (`T5`) se escriben tal cual. La relación se guarda siempre por ID, así que insertar o mover filas no la cambia: solo cambian los números que se ven. `hitos link` también acepta números de fila.
- **Desfase y adelanto:** `T1FS+2d` empieza 2 días laborables después de que T1 termine; `T3SS-1d` empieza un día *antes* que T3 (un desfase negativo es un adelanto); `T4FF+50%` termina cuando T4 más la mitad de su duración. El desfase se escribe en días (`d`), horas (`h`), semanas (`sem`) o `%` de la predecesora.
- **Cada relación tiene su propio desfase.** Con varias predecesoras (`T3FS+1d; T4FS+2d`), la tarea empieza cuando lo permite la más exigente; cambiar el desfase de una solo afecta a esa relación. `hitos link` sobre una relación existente cambia su tipo o desfase.
- Una relación con un **resumen** vale para todas sus tareas: hacia él, todas esperan; desde él, la sucesora espera a la última.

## 4. Recursos, asignaciones y costos

```
hitos resource add cocina.hitos ana --nombre "Ana López" --tarifa 35 --email ana@empresa.com
hitos resource add cocina.hitos fontaneria --nombre "Fontanería Ruiz SL" --externo --tarifa 45 --por-uso 60
hitos resource add cocina.hitos azulejo --nombre "Azulejo" --tipo material --unidad m2 --por-unidad 28
hitos set cocina.hitos T2 --recursos "fontaneria; ana[50%]"
hitos assign cocina.hitos T4 azulejo --cantidad 18
hitos set cocina.hitos T4 --costo-fijo 250
hitos resource list cocina.hitos
```

| Tipo | Qué es | Costo |
| --- | --- | --- |
| `work` (por defecto) | Personas o equipos, propios o `--externo` | Horas × tarifa + costo por uso |
| `material` | Se consume por cantidad | Cantidad × precio por unidad |
| `cost` | Un importe por asignación (viaje, licencia) | El importe (`--importe`) |

- **El trabajo** es duración × dedicación. El costo de la tarea suma sus asignaciones y su costo fijo; los resúmenes y el proyecto suman sus tareas.
- **Costo = gastado + restante.** Lo gastado sale del avance (estimación × % completado), de las horas que cada persona trabajó de verdad o del costo real que anotes. Lo restante es el trabajo previsto que falta. Así, si una tarea ya gastó más de lo previsto, su costo, su fase y el proyecto lo muestran.
- **Cambios de tarifa por fecha:** si una tarifa sube en mitad de una tarea, las horas antes del cambio pagan la tarifa vieja y el resto la nueva.
- **Calendarios de recurso:** un recurso con calendario propio hace que la tarea trabaje solo cuando coinciden la tarea y el recurso, como en los planificadores profesionales.
- **Sobreasignación:** Hitos avisa (HIT-Q040) cuando un recurso pasa de su capacidad en un día, con el pico en porcentaje. No nivela automáticamente.

### Costos: lo gastado, lo que falta y cuándo

> Los costos son estimaciones: Hitos los calcula con las tarifas, cantidades y avance que introduces. Los costos reales pueden variar; compáralos con tus facturas y tu contabilidad.

- **Información de la tarea → Costos** (doble clic en el número de fila): costo fijo y **cuándo cuenta** (al inicio, repartido en el trabajo, al final), el **costo real** (déjalo vacío para que salga del avance) y, por persona, **horas extra** y **trabajo real** en horas.
- **Trabajo real por persona:** cuando alguien anota las horas que trabajó de verdad, su costo es esas horas más el trabajo previsto que falta. Los demás siguen el avance.
- **Horas extra:** horas del trabajo que se pagan con la **tarifa de horas extra** de la persona (panel de Recursos). No cambian fechas ni el trabajo total.
- **Cuándo cuenta el costo** (del recurso o del costo fijo): no cambia cuánto cuesta algo, solo en qué mes cae. Un proveedor que cobra a la entrega es «al final»; un anticipo, «al inicio».
- **Vista Costos** (botón junto a **Gantt** y **Uso de recursos**): lo que cae en cada día, semana o mes por persona y en costos fijos, con la **curva S**: previsto (gastado + restante), línea base (discontinua) y lo gastado hasta la fecha de estado. También recursos propios, terceros y costos fijos por separado. En la terminal: `hitos costs plan.hitos --paso month` (`--json`, `--csv`).
- El **informe de estado** incluye la curva S y el reparto por origen.
- **Los planes guardados con una versión anterior** se abren tal cual. Hitos los recalcula: las fechas no cambian; los costos solo cambian donde se anotó un costo real mayor que lo estimado (ahora el costo lo muestra) o donde una tarifa cambia en mitad de una tarea.

Cambiar un recurso, sus ausencias y su disponibilidad:

```
hitos resource set cocina.hitos ana --capacidad 50% --tarifa 38 --calendario turno-tarde
hitos resource ausencia cocina.hitos ana --desde 2027-08-02 --hasta 2027-08-13 --nombre Vacaciones
hitos resource ausencia cocina.hitos ana --desde 2027-03-05 --horario 08:00-12:00 --nombre "Médico"
hitos resource disponible cocina.hitos ana --hasta 2027-03-14 --capacidad 0
hitos resource disponible cocina.hitos ana --desde 2027-03-15 --hasta 2027-04-30 --capacidad 50%
hitos resource disponible cocina.hitos ana --quitar
```

- **Ausencias** (vacaciones, baja, un día libre): son excepciones del calendario de la persona y **sí mueven las fechas** de sus tareas. Si no tiene calendario propio, Hitos crea `res-ana`, que hereda del suyo o del del proyecto, y se lo asigna. Con `--horario` se indican las horas que sí trabaja ese día.
- **Capacidad** (`--capacidad`): cuánto de su jornada dedica al plan (100 % = jornada completa). **Disponibilidad**: capacidad por periodos (`--desde`/`--hasta`, cada uno opcional); para un día vale el último periodo que lo cubre y, si ninguno, la capacidad general. Solo cuenta para la sobreasignación: no mueve fechas.
- `hitos resource list` muestra el calendario y la capacidad de cada recurso (`+2p`: dos periodos de disponibilidad).
- **Redistribuir recursos** (como la redistribución de los planificadores profesionales): `hitos level plan.hitos`, o el botón **Redistribuir recursos** del panel Recursos del visor. Retrasa tareas sin empezar para que nadie quede sobreasignado: de las que coinciden, espera la que empieza más tarde (y, a igualdad, la que tiene más holgura) hasta que termina la otra. El retraso queda en la tarea (`levelingDelay`, columna «Retraso de redistribución») y «Por qué esta fecha» lo explica. Se mide en días naturales, como en los planificadores profesionales («3 edías»), y pasa tal cual al exportar o importar MSPDI. No mueve tareas empezadas ni con MSO/MFO; si algo no se puede resolver, lo dice. **Borrar redistribución** (o `hitos level plan.hitos --quitar`) quita todos los retrasos. Se puede deshacer.

### Elegir recursos y ver su uso (en el navegador)

- **Selector de recursos.** Doble clic (o Enter) en la columna Recursos, o el botón **Recursos…** de la barra, abre el selector. Filtra por nombre, **grupo o departamento** (campo `group` del recurso: «Eléctrico», «Civil»…), propios o externos, tipo y **«Solo disponibles en estas fechas»**. Junto a cada persona se ve lo ocupada que está en las fechas de la tarea fuera de ella (en rojo si ya está llena). Se marca a quien haga falta y se escribe su % («20» = 20 % de su jornada). Desde ahí también se crea un recurso nuevo. Escribir directamente en la celda (`pedro[20%]; ana`) sigue funcionando.
- **Varias filas a la vez.** Con varias filas elegidas (Ctrl o Mayús + clic), el selector asigna a todas. Quien está solo en algunas aparece a medio marcar y no cambia si no se toca.
- **Un supervisor en una fase.** Se asigna a la fase (el resumen), por ejemplo `marta[20%]`: trabaja ese 20 % durante todo el lapso de la fase, que sigue a la fase si se mueve. Se le puede asignar además a tareas sueltas; las cargas se suman. Su costo cuenta en la fase y su avance es el de la fase.
- **Uso de recursos.** El botón **Uso de recursos**, junto a **Gantt**, muestra cada persona por días, semanas o meses en % de una jornada completa, en rojo donde algún día pasa de su capacidad. ▸ despliega sus tareas; un clic en una celda muestra qué tareas la llenan, con **Ver en el Gantt** y **Redistribuir recursos**. Se filtra por grupo, propios o externos y «Solo sobreasignados».
- **Filtro del Gantt por recurso.** El desplegable **Recurso** del Gantt muestra solo las tareas y fases de esa persona.
- El grupo se pone en el panel Recursos (campo «Grupo / departamento») o con `hitos resource set plan.hitos pedro --grupo Eléctrico`.

## 5. Calendarios y festivos

Un calendario dice qué días y horas se trabaja. El del proyecto vale para todas las tareas; una tarea o un recurso pueden tener el suyo.

```
hitos calendar list cocina.hitos
hitos calendar show cocina.hitos lun-vie-8-17          # semana resuelta, horas por día y semana, excepciones
hitos calendar set cocina.hitos lun-vie-8-17 --dias lun-vie --horario 08:00-12:00,13:00-17:00
hitos calendar set cocina.hitos lun-vie-8-17 --dia vie --horario 08:00-14:00 --dia sab --libre
hitos calendar set cocina.hitos lun-vie-8-17 --dia vie --horario -      # el viernes vuelve al horario general
hitos calendar set cocina.hitos lun-vie-8-17 --horas-dia 8
```

- **Horario por día de la semana:** `--dias` fija los días laborables y `--horario` el horario general; `--dia X --horario ..` da a un día su propio horario y `--dia X --libre` lo deja sin trabajo. Los días se escriben `lun-vie`, `lun,mié,vie` o `1,2,3` (1 = lunes).
- **Horas por día** (`--horas-dia`, como en los planificadores profesionales): cuántas horas es "1d" al escribir duraciones. Por defecto, la jornada más larga de la semana.

**Calendarios base.** Un calendario puede heredar de otro: toma su semana y sus festivos y añade lo suyo (si coinciden en un día, manda el suyo). Así, un festivo puesto en el calendario del proyecto llega a todos los calendarios de personas basados en él.

```
hitos calendar new cocina.hitos turno-tarde --nombre "Turno de tarde" --base lun-vie-8-17
hitos calendar set cocina.hitos turno-tarde --horario 14:00-22:00
hitos calendar new cocina.hitos taller --preset lun-sab-8-17      # predefinidos: lun-vie-8-17, lun-vie-7-16, lun-sab-8-17, 24x7
hitos calendar default cocina.hitos taller                        # pasa a ser el del proyecto
hitos calendar remove cocina.hitos taller                         # solo si nadie lo usa
```

**Festivos y excepciones:**

```
hitos calendar exception cocina.hitos lun-vie-8-17 --fecha 2027-03-19 --nombre "San José"
hitos calendar exception cocina.hitos lun-vie-8-17 --fecha 2027-08-02 --hasta 2027-08-13 --nombre "Cierre"
hitos calendar exception cocina.hitos lun-vie-8-17 --fecha 2027-12-24 --horario 08:00-12:00 --anual --nombre Nochebuena
hitos calendar exception cocina.hitos lun-vie-8-17 --fecha 2027-04-10 --horario 08:00-13:00 --nombre "Sábado de recuperación"
hitos calendar import-ics cocina.hitos lun-vie-8-17 festivos-2027.ics
hitos calendar remove-exception cocina.hitos lun-vie-8-17 --fecha 2027-03-19      # o --nombre "San José"
```

Sin `--horario`, el día (o el rango) no se trabaja; con `--horario`, se trabaja solo en esas horas, también en un día que normalmente es libre. `--anual` la repite cada año. Repetir una fecha reemplaza la excepción anterior; importar el mismo `.ics` dos veces no duplica festivos.

Los calendarios de cada persona y sus ausencias están en la sección 4.

## 6. Línea base

```
hitos baseline cocina.hitos --nombre "Presupuesto aceptado"           # BL0, y queda activa
hitos baseline cocina.hitos --id BL1 --nombre "Replanificación abril"
hitos baseline cocina.hitos --activa BL1
hitos baseline cocina.hitos --id BL0 --solo T7,T8                       # añade tareas nuevas sin tocar el resto
hitos baseline cocina.hitos --comparar BL0 BL1
```

Con una línea base activa, `show` y el visor muestran la variación de fechas (días laborables) y de costo.

En el visor, el panel **Líneas base** (debajo de Calendarios) hace lo mismo sin la terminal: guardar una nueva o sobrescribir una existente (pide confirmación y se puede deshacer), guardar solo las tareas seleccionadas y elegir con cuál se compara. Para no perder la comparación con el contrato, guarda cada replanificación como una línea base nueva y deja la original.

## 7. Actualizar el avance

```
hitos progress cocina.hitos --estado 2027-03-08 --al-dia     # lo previsto hasta esa fecha se da por hecho
hitos progress cocina.hitos T2 --pct 40 --falta 3d           # va al 40 % y faltan 3 días, no los previstos
hitos progress cocina.hitos T3 --fin 2027-03-05              # terminada
hitos progress cocina.hitos T5 --inicio 2027-03-09
```

- `--al-dia` es "Actualizar proyecto" de MS Project. Después se corrigen solo las tareas que no fueron según lo previsto.
- **Lo pendiente** nunca empieza antes de la fecha de estado.

### "Vamos tarde: necesitamos 2 días más"

Lo habitual a mitad de una tarea: va al 50 %, la fecha de estado es hoy y se ve que hacen falta al menos dos días más de lo previsto.

```
hitos progress cocina.hitos T2 --pct 50                 # lo hecho
hitos progress cocina.hitos T2 --falta +2d              # lo que falta, dos días más de lo que quedaba
hitos set cocina.hitos T2 --fin 15/03/2027              # o directamente: terminará el 15/03
```

- `--falta` admite un valor (`3d`, lo que falta a partir de ahora) o un cambio (`+2d`, `-1d`). El fin se mueve y las sucesoras con él; el motor cuenta lo pendiente desde donde se reanuda el trabajo (el fin de lo hecho o, si es posterior, la fecha de estado).
- Si luego sube el porcentaje, lo hecho de más se descuenta de lo que faltaba: el trabajo total no cambia, como en los planificadores profesionales.
- `--inicio -` borra el inicio real (la tarea vuelve a "sin empezar") y `--fin -` borra el fin real (la reabre).

### Valor ganado

Con una **fecha de estado** y una **línea base con costos**, Hitos calcula el valor ganado con el método habitual (Earned Value):

- **PV (valor planificado):** lo que la línea base preveía gastar hasta la fecha de estado.
- **EV (valor ganado):** el costo de la línea base por el % completado.
- **AC (costo real):** lo gastado.
- **SPI** = EV / PV (menor que 1: vas atrasado) y **CPI** = EV / AC (menor que 1: gastas más de lo previsto).
- **EAC:** cuánto costará al final si sigue el mismo rendimiento de costo; **VAC:** la diferencia con el presupuesto.

`hitos show` lo resume en una línea; en el visor aparece la tarjeta **Valor ganado** y, en Columnas, «Valor planificado», «Valor ganado», SPI, CPI y EAC por tarea y por fase.

### Vista Semanal: quién tiene qué esta semana

El botón **Semanal**, junto a **Gantt**, lista las tareas de esta semana y las siguientes, como un tablero de equipo. Cada fila muestra quién la hace y quién es responsable, un estado en color, el avance, la fecha de fin y una línea con lo importante («Debía terminar el mié 25/11», «Espera a: Permiso», el motivo del bloqueo).

- **Estado**, lo calcula Hitos, nadie tiene que mantenerlo: *Terminada*, *En curso*, *Sin empezar*, *En espera* (una tarea de la que depende no terminó), *Atrasada* (ya debía haber empezado o terminado, va atrasada en su % completado, termina después de su línea base o de su fecha límite) y *Bloqueada*.
- **Bloqueada** es lo único que se marca a mano, para un problema que el plan no ve (falta un permiso, se espera al cliente): en la información de la tarea, marca **Bloqueada** y escribe el motivo. No mueve fechas.
- **Lo hace** y **Responsable** son dos preguntas distintas. *Lo hace* son los recursos asignados a la tarea (Recursos en el Gantt): cuentan sus horas y costos. *Responsable* es quien responde por ella y la sigue; se elige en la información de la tarea, para una tarea o para una fase entera, y las tareas de la fase lo heredan («Ana (fase)»). El jefe de una fase no necesita estar asignado a ninguna tarea, así que no suma horas. El Gantt también lo muestra: **Vista → Columnas → Responsable**.
- «Esta semana» es la de la fecha de estado; sin ella, la de hoy. **Por semana**, **Por responsable** (lo que sigue cada jefe, con quién hace cada tarea) o **Por recurso** (el trabajo de cada uno); cuántas semanas, una sola persona, ocultar terminadas.
- **Borrador de correo** (con **Por responsable** o **Por recurso**): descarga un correo por persona con todas sus tareas (para un responsable, con quién hace cada una), agrupadas en atrasadas, bloqueadas, en curso, empiezan esta semana, próximas y terminadas. Ábrelo con doble clic: se abre en Outlook (o tu programa de correo) como borrador, dirigido al correo de la persona, listo para revisar y enviar. No se envía nada solo, y cada persona recibe un correo, nunca uno por tarea.
- En la terminal: `hitos week plan.hitos [--persona ana] [--semanas 3]`, y `--eml carpeta` escribe los borradores de todos los responsables (`--para recurso`: de todos los recursos).

## 8. Triggers: reaccionar a lo que pasa

```
hitos trigger recipes
hitos trigger add cocina.hitos --receta hito-se-mueve --dias 1 --clase payment --avisar correo --para cliente@ejemplo.com
hitos trigger add cocina.hitos --receta fin-se-atrasa --dias 5 --agente planificador
hitos trigger add cocina.hitos --receta tarea-terminada --tarea M1 --api erp-facturas
hitos trigger activate cocina.hitos TR-1
hitos run cocina.hitos                 # una pasada: detecta cambios, ejecuta lo activo, deja lo de riesgo alto para aprobar
hitos runs cocina.hitos                hitos approve cocina.hitos <ejecución>
```

- **Todo trigger nace sin activar.** Un trigger nuevo o modificado no actúa hasta que alguien lo revisa y lo activa.
- **Los alias** (`correo`, `planificador`, `erp-facturas`) se configuran en `.hitos-runtime/<proyecto>/connectors.json`, fuera del plan.
- **Las acciones de riesgo alto** (agente, programa local) siempre esperan aprobación.

## 9. Deshacer, historial y simulación

```
hitos history cocina.hitos
hitos undo cocina.hitos        hitos redo cocina.hitos
hitos set cocina.hitos T4 --duracion 6d --dry-run       # muestra el efecto sin guardar
hitos apply cocina.hitos cambios.json                   # una transacción escrita a mano
```

- El historial se guarda en `.hitos-history/` junto al plan. Guarda los últimos 200 cambios y 30 copias diarias. Para cambiarlo en tu equipo, escribe `{"history": {"entries": 500, "backups": 90}}` en `settings.json` de tu carpeta de configuración (`%APPDATA%\hitos`, `$XDG_CONFIG_HOME/hitos` o `~/.config/hitos`), o define `HITOS_HISTORY_ENTRIES` y `HITOS_HISTORY_BACKUPS`, que tienen prioridad. `0` significa sin límite.
- Si el archivo cambió fuera de Hitos, `undo` se niega salvo con `--force`.

## 10. Trabajar en el navegador

```
hitos serve cocina.hitos --abrir
hitos serve cocina.hitos --abrir --triggers     # además, el runtime reacciona a cada cambio
```

- **Guardado:** el visor se abre en `http://127.0.0.1:7311`, y cada edición se guarda en el archivo y en el historial. Deshacer y rehacer del visor usan ese mismo historial.
- **Seguridad:** solo escucha en tu equipo, y cada sesión usa un token aleatorio.
- **Sin servidor:** `hitos export-html cocina.hitos -o cocina.html --wasm dist/hitos.wasm` genera un archivo autónomo que también permite editar y guardar una copia.

**Editar como en un planificador profesional.** Doble clic, Enter o F2 sobre una celda la edita (o empieza a escribir encima); Tab pasa a la siguiente y Enter confirma y baja a la fila siguiente.

- **Número de fila («#»):** la primera columna numera las filas en el orden del esquema, como el Id de MS Project. Es el número que se escribe en las predecesoras. Al insertar o mover filas los números cambian, pero las relaciones no: se guardan por el ID permanente de cada tarea (`T5`), que se ve en el panel de la derecha junto a «Fila n».
- **Escribir tareas seguidas:** la última fila de la tabla, «Escribe una tarea nueva…», crea una tarea al escribir su nombre. Enter la crea y deja lista la siguiente; Tab la crea y pasa a su duración (después, Enter vuelve a la fila nueva). En un plan vacío es la primera fila. Las tareas nuevas duran 1 d, empiezan lo antes posible y no se vinculan solas.
- **Insertar en cualquier sitio:** al pasar el ratón por una fila aparece un «+» a la izquierda que inserta una tarea **debajo**, al mismo nivel (en una fase abierta, como su primera tarea). La tecla **Insertar** la inserta **encima** de la fila elegida, como en los planificadores profesionales. La tarea nueva queda lista para escribir su nombre.
- **Pegar desde Excel:** con la celda de un nombre elegida (o escribiendo en la fila nueva), pegar varias líneas crea una tarea por línea debajo de esa fila. Si lo pegado tiene una segunda columna, es la duración (`Fachada⇥4d`).
- **Elegir predecesoras con clic:** mientras editas la celda de predecesoras (o con el «+» que aparece en ella), haz clic en cualquier otra fila o en su barra: se añade su número (FS). Un aviso arriba lo recuerda; Enter aplica y Esc cancela. En el panel de la derecha, «Elegir en la tabla» hace lo mismo pero vincula en cada clic, hasta pulsar Esc. La tabla de predecesoras del panel muestra cada una como `#3 Nombre` y su fila «Añadir» acepta un número de fila.
- **Vincular varias:** elige filas con Ctrl+clic (sueltas) o Mayús+clic (un tramo) y pulsa **Vincular** (Ctrl+F2): quedan en cadena fin a comienzo en orden de fila. **Desvincular** (Ctrl+Mayús+F2) quita las relaciones entre las elegidas; con una sola fila, todas las suyas. Si eliges una fase y sus tareas, la fase se salta.
- **Vincular arrastrando:** al pasar el ratón por una barra aparece un pequeño círculo antes de su comienzo y otro después de su final, fuera de la barra para que una barra corta tenga los dos. Arrastra uno hasta otra fila: donde lo sueltas decide el otro extremo. A la izquierda del centro de la barra de esa fila vincula con su comienzo, a la derecha con su fin; vale toda la fila, no solo la barra, así que las barras cortas se aciertan igual. Desde el círculo del fin, a la mitad izquierda da fin a comienzo (FS) y a la derecha FF; desde el del comienzo, SS o SF. Mientras arrastras se ve la línea, un punto en el extremo que se va a unir y el tipo de relación. Esc cancela. Arrastrar la barra sigue moviéndola, y su borde derecho sigue cambiando el fin.
- **Reparto entre tabla y Gantt:** la línea vertical entre la tabla y el diagrama se arrastra (o se mueve con las flechas tras enfocarla). Con la tabla más estrecha, «#» y el nombre quedan fijos y las demás columnas se desplazan con la barra que aparece debajo (o Mayús + rueda del ratón); más ancha que la tabla, alarga la columna del nombre. Este navegador recuerda el ancho; doble clic lo restablece.

| Tecla | Qué hace |
| --- | --- |
| Enter, F2, doble clic | Editar la celda (escribir encima también la edita) |
| Enter (editando) | Confirmar y bajar a la fila siguiente; en la última, abre la fila nueva |
| Tab / Mayús+Tab (editando) | Confirmar y pasar a la celda siguiente / anterior |
| Esc | Cancelar la edición, el modo elegir o un arrastre |
| Flechas | Moverse por la tabla; Mayús+↑/↓ amplía la selección de filas |
| Tab / Mayús+Tab sobre un nombre | Sangrar / quitar sangría (también Alt+Mayús+→/←) |
| Insertar | Insertar una tarea encima de la fila elegida |
| Supr | Eliminar la fila elegida |
| Ctrl+F2 / Ctrl+Mayús+F2 | Vincular / desvincular las filas elegidas |
| Ctrl+clic, Mayús+clic | Elegir varias filas |
| Ctrl+Z / Ctrl+Y | Deshacer / rehacer |

- **Columnas:** Inicio y Fin se ven por defecto y se pueden escribir (inicio → «No comenzar antes del»; fin → duración, o lo que falta si ya empezó). En «Columnas» se añaden Restante (acepta `+2d`), Inicio real, Fin real y Restricción (`SNET 10/03/2027`, `ALAP`; vacío = lo antes posible). Una tarea con restricción muestra un pequeño calendario junto al nombre; pasa el ratón por encima para ver cuál.
- **Arrastrar barras:** mover una barra fija su inicio (SNET en esa fecha, por días enteros); arrastrar su borde derecho cambia el fin (la duración, o lo que falta si ya empezó). Los hitos también se arrastran. Mientras arrastras ves la fecha nueva; Escape cancela. Una tarea terminada no se arrastra, y una empezada solo se estira. Funciona con ratón y con el dedo; con el teclado, las celdas hacen lo mismo.
- **Mover filas arrastrando:** agarra el número de fila (al pasar el ratón aparece una agarradera punteada a su izquierda) y arrástralo. Suelta **entre dos filas** y queda ahí, al nivel de la de arriba (o como primera de un resumen abierto); una línea marca el sitio. Suelta **sobre una fila** y queda dentro de ella, al final; si era una tarea, pasa a ser resumen, igual que al sangrar. Un resumen se mueve con todo lo que contiene. Las relaciones no cambian: solo los números de fila. Con varias filas elegidas (Ctrl o Mayús + clic), arrastra cualquiera de ellas y se mueven todas, seguidas y en su orden. Esc cancela. Solo con la vista «Todo» y con ratón.
- **Imprimir o guardar como PDF:** el botón **Imprimir** (o Ctrl+P) imprime el plan tal como lo ves (filas plegadas, filtros y columnas) en horizontal, con el Gantt ajustado al ancho de la hoja, la línea de la fecha de estado y la línea base. Para un PDF, elige «Guardar como PDF» en el diálogo del navegador.
- **Actualizar tarea** (panel de la derecha, al elegir una tarea): % completado, inicio real, duración restante y fin real, como el cuadro de MS Project. Los botones «+1 d» y «+2 d» suman días a lo que falta: es la forma rápida de decir "vamos tarde". Debajo, la restricción.
- **Columna Sucesoras:** como en los planificadores profesionales, con la misma sintaxis que las predecesoras (`5; 7SS+1d`). Escribirla reemplaza todas las sucesoras de esa fila. Si no la ves, añádela en «Columnas».
- **Vincular resúmenes:** las filas de resumen también admiten predecesoras y sucesoras (celda, panel o arrastrando). Una relación con un resumen hace esperar a todas sus tareas; cada tarea conserva además las suyas y manda la fecha más tardía (especificación §7.5). Un resumen no se puede vincular con una tarea que contiene.
- **Predecesoras y sucesoras:** el panel muestra una tabla por lado, una fila por relación, con su tipo y su desfase (`2d`, `-1d` para un adelanto, `4h`, `50%`) y un botón para quitarla; la última fila añade una. Desde una tarea se editan también las relaciones con sus sucesoras. La columna de predecesoras (`1FS+2d; 3SS-1d`, por número de fila) sigue siendo la forma rápida; al pasar el ratón por la celda se ven los nombres. Al pasar el ratón por una barra se ven sus predecesoras con sus desfases.
- **Cada cambio** se guarda con una etiqueta en español en el historial, y Deshacer lo revierte.

### Más herramientas del navegador

- **Copiar, cortar y pegar filas** (Ctrl+C/X/V), con su jerarquía, relaciones y recursos, también en otro plan. **Rellenar hacia abajo** (Ctrl+D) y **Ctrl+Enter** para aplicar lo que escribes a todas las filas elegidas.
- **Buscar** (Ctrl+F) por nombre, ID, número de fila o notas. **Clic derecho** (o Mayús+F10) en una fila: insertar, copiar, cortar, pegar, sangrar, vincular, recursos, información, notas.
- **Ordenar** con un clic en la cabecera de una columna (dentro de cada fase) y **filtrar** con el cuadro «Filtrar…», en una columna o en todas.
- **Notas** en el panel de la derecha, con un icono en la fila. Columnas nuevas: EDT, holgura total, comienzo y fin previstos, variaciones y fecha límite (editable).
- **Información de la tarea** (Mayús+F2 o doble clic en «#»): General, Predecesoras, Recursos, Avanzado (calendario, restricción) y Notas, y el **color de la barra**.
- Fila **Mostrar**: ruta crítica activable, línea de progreso, escala de tiempo, vista dividida (Gantt y uso de los recursos de la fila elegida) y qué línea base se dibuja. **Tarea periódica…** crea una fase con una tarea por repetición.
- **Exportar**: MS Project (XML), la tabla visible en CSV y el `.hitos`. **Informe de estado**: cifras clave, hitos, tareas atrasadas, ruta crítica, recursos sobreasignados y cambios de la semana, para imprimir o guardar en PDF.
- **Historial**: todos los cambios con quién y cuándo; comparar o volver a una versión (queda como un cambio más), ponerle nombre y usar las copias diarias.
- **Reglas**: activar, pausar y añadir triggers desde recetas, aprobar ejecuciones y configurar conectores (correo SMTP, webhook) sin guardar contraseñas.
- **IA**: conectar un modelo de cualquier proveedor, preguntar con peticiones rápidas y aceptar o rechazar cada propuesta viendo su efecto en el fin. También `hitos ask plan.hitos "pregunta"`.
- **Ayuda** abre la guía rápida; **F1**, los atajos de teclado.

## 11. Varios proyectos

Hay dos maneras de juntar proyectos:

**Insertar** (copia y fusiona en un solo plan):
```
hitos insert planta.hitos montaje-electrico.hitos --bajo F3
```
Los IDs que chocan se prefijan (`otro.T5`), las relaciones se reasignan, los calendarios iguales se reutilizan y un recurso con el mismo ID es el mismo recurso.

**Programa** (cartera: cada proyecto sigue en su archivo y se calculan juntos):
```
hitos program new plantas.hitos --nombre "Programa de plantas 2027" --inicio 2027-03-01
hitos program add plantas.hitos edificio-norte.hitos --id norte
hitos program add plantas.hitos edificio-sur.hitos --id sur
hitos program link plantas.hitos norte:M3 sur:E1 --tipo FS --desfase 2d
hitos program schedule plantas.hitos -o plantas.combinado.hitos
hitos program export-html plantas.hitos -o plantas.html --wasm dist/hitos.wasm
```
- **Inicio de cada proyecto:** cada subproyecto respeta su propio inicio.
- **Recursos compartidos:** un recurso con el mismo ID en dos proyectos es la misma persona, y su sobreasignación se ve sumando ambos.
- **Proyecto no disponible:** si falta su archivo, se usan sus últimas fechas conocidas y se marca como desactualizado.
- **En el visor,** cada proyecto es una fila de nivel 1. Con el selector de nivel se ve la cartera por fases (nivel 2) sin el detalle.

### Cartera: el estado de todos tus proyectos de un vistazo

Una **cartera** muestra varios planes juntos, el peor primero, para que un gerente vea de un vistazo qué se está desviando. Solo lee los planes: desde ella no se modifica el plan de nadie.

**Crearla.** En la pantalla de inicio, **Nueva cartera** → ponle un nombre, marca los planes y pulsa **Crear cartera**. Se guarda como archivo `.hitos` junto a tus planes y aparece en **Mis planes** con la etiqueta «Cartera». Con comandos: `hitos portfolio new obras.hitos --nombre "Obras 2027" norte.hitos sur.hitos`.

**Lo que ves**, una fila por plan:
- Un **semáforo** y el motivo en una línea: rojo (*desviado*), ámbar (*en riesgo*), verde (*en plazo*) o gris (*archivo no disponible*).
- **Fin** y **desvío** frente a la línea base, **avance**, **costo** frente a la línea base, el **próximo hito**, las **tareas atrasadas**, las **dependencias** de otros planes en riesgo y cuándo se **actualizó** el plan (su fecha de estado).
- Haz clic en una fila para ver todos los motivos y las tareas atrasadas. **Abrir plan** lo abre en el editor; su botón de pantalla de inicio te devuelve a la cartera.
- Debajo: una **línea de tiempo** con una barra por plan, su fin de línea base y su próximo hito, y la lista de **dependencias en riesgo**.

**El semáforo:**
- **Rojo:** fin 10 o más días laborables después de la línea base, costo un 10 % o más por encima, una fecha límite que no se va a cumplir o un plan que no se puede calcular.
- **Ámbar:** cualquier desvío o sobrecosto, tareas atrasadas, una dependencia de otro plan en riesgo, sin línea base, o un plan **sin actualizar**: su fecha de estado tiene más de 14 días, o no tiene aunque ya empezó. Un plan que parece en plazo pero nadie actualizó es el caso peligroso.
- **Verde:** nada de lo anterior.
- Los umbrales se cambian en el archivo de la cartera: `"project": {"portfolio": {"redSlipDays": 10, "redCostPercent": 10, "staleDays": 14}}`.

**Siempre al día.** La cartera guarda dónde está cada plan, no una copia. Cada vez que se abre, y cada pocos segundos mientras está abierta, lee los planes tal como sus dueños los guardaron por última vez. Guarda los planes y la cartera en una **carpeta compartida** (una unidad de red, o una biblioteca de SharePoint, OneDrive o Teams sincronizada en el equipo): las rutas se guardan relativas a la cartera, así que funcionan en cualquier equipo aunque cambie la letra de unidad. Si un plan no se puede leer, se muestran en gris sus últimas fechas conocidas.

**Qué más muestra la cartera:**
- **Tendencia:** para cada plan, si está peor o mejor que la semana pasada (▲ peor, ▼ mejor, = sin cambios): su color anterior si cambió, cuántos días laborables se movió su fin y cuánto cambió su costo. La cartera guarda una foto por semana en su propio archivo, así que la tendencia aparece a partir de la segunda semana. Arriba se ve cuántos planes empeoraron.
- **Todos los planes:** el presupuesto (los costos de la línea base), el costo previsto y la diferencia, si todos los planes usan la misma moneda.
- **Hitos de los próximos 30 días** de todos los planes, por fecha, con su desvío frente a la línea base, si no llegan a su fecha límite y quién es el responsable (el *responsable* del hito o de su fase). Los 30 días se cambian con `"milestoneDays"`.
- **Personas sobrecargadas entre proyectos:** alguien que trabaja en varios planes puede estar bien en cada uno y aun así tener más trabajo del que puede hacer cuando se juntan. La cartera suma la carga diaria de cada persona desde hoy y lista quién supera su capacidad, cuándo y en qué planes. Se reconoce a la misma persona por su correo o, si no tiene, por su nombre, así que pon a cada persona el mismo correo en todos los planes. No cambia los semáforos.
- **Gantt combinado** (segunda pestaña): todos los planes en una misma escala de tiempo, el peor primero, con sus fases o todas sus tareas (**Mostrar**: planes, fases, todas las tareas; haz clic en un plan para abrirlo o cerrarlo). Las barras muestran el avance, las tareas críticas y la línea base. Solo lectura: las fechas se cambian en el propio plan.
- **Nota del gerente** en cada plan: haz clic en la fila, escribe la acción acordada o el siguiente paso y pulsa **Guardar nota**. Se guarda en el archivo de la cartera con su fecha, nunca en el plan, y aparece bajo el nombre del plan.

**Enviarla.** **Informe (HTML)** guarda la cartera en un solo archivo que se abre en cualquier navegador sin Hitos. **Borrador de correo** guarda un `.eml` con el resumen en texto y el informe adjunto: se abre en Outlook u otro programa de correo para añadir destinatarios y enviarlo; no se envía nada solo. **Imprimir / PDF** imprime la página o la guarda como PDF.

En la terminal: `hitos portfolio obras.hitos` muestra el mismo resumen (`--json` para otros programas, `--html informe.html` para el informe, `--eml borrador.eml` para el borrador de correo).

### Ver otros proyectos dentro del tuyo (referencias)

Tu plan depende de proyectos que no controlas: el de un proveedor, el de ingeniería, el de otra obra. Con una **referencia** los ves dentro del tuyo, al día y en solo lectura, y vinculas tus tareas a lo que te entregan. Su archivo nunca se modifica.

**1. El otro proyecto publica sus hitos de interfaz.** Solo lo que publica se puede vincular desde fuera; el resto es suyo:
```
hitos publish montaje.hitos M1                      (entrega: otros pueden depender de él)
hitos publish montaje.hitos M2 --clave fat           (con una clave elegida)
hitos publish montaje.hitos T9 --necesita            (necesita algo de fuera)
```
La clave (`tablero-en-obra`, `fat`) no cambia aunque cambie el número o el nombre de la tarea: el dueño puede reorganizar su plan sin romper a nadie.

**2. Tú lo añades como referencia y te vinculas.** En el visor (`hitos serve`): botón **Otros proyectos**, arriba a la derecha → elige el plan en la lista (busca los `.hitos` de tu carpeta y de las de al lado) o escribe su ruta → **Añadir proyecto**. Para publicar una tarea tuya, selecciónala: en su panel está **Publicar para otros planes**. Con comandos:
```
hitos ref add obra.hitos ../proveedor/montaje.hitos        (nombre corto: montaje-electrico)
hitos link obra.hitos montaje-electrico#tablero-en-obra T2
```
- En el visor, sus elementos aparecen después de los tuyos, en gris y con un candado. También puedes escribir su número de fila en la columna Predecesoras, o arrastrar desde su barra.
- Al vincular, tu tarea se publica sola (como «necesita» o «entrega»), para que el otro vea que dependes de él.
- `hitos publish obra.hitos --sugerir` publica de una vez todas tus tareas vinculadas con otros planes.

**Ver todo y vincular a cualquier tarea.** Por defecto ves el plan completo del otro, plegado en una fila (despliégalo con ▸). Sus hitos publicados llevan su clave (`#tablero-en-obra`): son compromisos y conviene usarlos. También puedes vincularte a cualquier otra tarea suya (`montaje-electrico:T5`), con un aviso (`HIT-M027`): es planificación interna y puede cambiar sin que sepan que dependes de ella. Nunca se crean vínculos entre dos tareas del otro plan.

**Si tu tarea es predecesora de una suya**, su tarea no se mueve: le llega una **solicitud**. Cuando abre su plan ve «Obra norte pide que tu Conexionado empiece después de su Fabricar tablero», con **Ver**, **Rechazar** y **Aceptar**. Si acepta, su plan añade solo la referencia al tuyo y el vínculo, y desde entonces su tarea sigue a la tuya. Si rechaza, no cambia nada y no se le vuelve a preguntar. En tu plan, el vínculo muestra «pendiente», «aceptado» o «rechazado». Si quitas un vínculo aceptado, a él le llega un aviso para que decida si quita el suyo. Con comandos: `hitos requests montaje.hitos` y `hitos requests montaje.hitos accept 1`. La solicitud se guarda junto a su plan en `montaje.hitos.requests`; su `.hitos` nunca se toca.

**3. Qué pasa cuando cambian las fechas:**
- **Su entrega se atrasa:** tu tarea se mueve. Con `hitos serve` abierto lo ves solo en unos segundos («Referencias actualizadas»); sin él, con `hitos ref refresh obra.hitos`. `hitos ref list obra.hitos` dice si alguno cambió desde la última lectura.
- **Tu entrega llega tarde a lo que el otro necesita:** su tarea no se mueve. Ves el aviso `HIT-M023` («T1 llega 2 días laborables tarde para "tablero" de "ingenieria"») y la holgura negativa.
- **Deja de publicar un hito al que estás vinculado:** el vínculo no se borra; queda roto (`HIT-M024`) y conserva su última fecha.
- **Su archivo no está** (otra carpeta, otro equipo): se usa la última copia guardada en tu plan, marcada como desactualizada.
- Los otros planes no cuentan para tu fin ni para tu ruta crítica.

**Qué ve el otro de tu plan:** todo, salvo costos, recursos, correos y notas. Para mostrarle solo tus hitos publicados (por ejemplo a un cliente), pon `"share": "published"` en `project`. Nunca se copian costos, recursos, correos ni notas.

### Dueño y edición en curso

```
hitos user "Ana Pérez"            (tu nombre en este equipo, una vez)
hitos owner montaje.hitos         (desde ahora el plan es tuyo)
```
- Quien no es el dueño lo abre en **solo lectura**, con un aviso y dos botones: **Hacer una copia mía** (otro proyecto, del que es dueño) o **Editar igualmente** (queda en el historial).
- Mientras alguien lo edita con `hitos serve`, al lado del archivo hay un `montaje.hitos.lock`. Quien lo abre a la vez lo ve en solo lectura y le llegan los cambios cuando el otro guarda. Si el programa se cerró mal, el bloqueo caduca a los 10 minutos.
- Son acuerdos entre personas, no permisos: quien puede escribir el archivo puede cambiarlo. Los permisos de verdad llegarán con el servidor.

## 12. Consultas SQL

```
hitos query cocina.hitos --tablas
hitos query cocina.hitos "SELECT i.name, c.finish, c.total_slack_days FROM items i JOIN computed c ON c.item_id = i.id WHERE c.critical ORDER BY c.start"
hitos query cocina.hitos "SELECT * FROM downstream d JOIN items i ON i.id = d.descendant_id WHERE d.item_id = 'T2'" --csv
hitos query cocina.hitos "SELECT * FROM events" --antes cocina-semana-anterior.hitos
hitos query cocina.hitos "SELECT * FROM impact ORDER BY finish_delta_days DESC" --impacto T2=P5D
```
- **Solo lectura:** solo se admiten consultas de lectura, el archivo nunca se modifica.
- **Tablas:** `project`, `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`, `events` (con `--antes`) e `impact` (con `--impacto`).
- **Salida:** `--json` y `--csv` cambian el formato.

## 13. Agentes (cualquier IA, motor de agentes o agente propio)

Un agente **lee el plan y propone cambios**; nunca escribe en él. El motor recalcula cada propuesta y tú decides.

### Conectar una IA (opcional)

Hitos funciona entero sin IA: el botón **Revisión**, el Gantt, los recursos, los costos, los informes y las importaciones no la necesitan nunca. El botón **IA** abre el asistente; si aún no hay nada conectado, muestra un formulario corto:

1. **Tipo:** *Ollama (en este equipo)*, *OpenAI o compatible* (también Mistral, Groq, OpenRouter, DeepSeek, LM Studio…) o *Anthropic*.
2. **Dirección:** déjala vacía para usar la del proveedor; rellénala solo para otro servicio compatible o un servidor en otro sitio.
3. **Modelo:** con Ollama, la lista ofrece los modelos instalados en este equipo; con los demás, el nombre del modelo del proveedor.
4. **Clave de API** (no con Ollama): la clave de tu cuenta en el proveedor.
5. **Conectar.** Hitos comprueba primero que el servicio responde, que acepta la clave y que el modelo existe, y si algo falla lo dice claramente (por ejemplo «Ollama no responde» o «Instálalo con: ollama pull qwen3:8b»).

- **Una vez por equipo:** la conexión sirve para todos tus planes. Se guarda en tu carpeta de configuración (`%APPDATA%\hitos\connectors.json` en Windows, `~/.config/hitos/` en los demás), nunca en un plan, así que compartir un plan no la comparte.
- **La clave nunca se escribe en un archivo:** va al almacén de credenciales del sistema (Administrador de credenciales de Windows, el llavero de macOS o el Secret Service de Linux, entrada `Hitos/<nombre>`). Si prefieres una variable de entorno, indica su nombre en *Avanzado*.
- **Ollama** es gratis y el plan no sale de tu equipo: instálalo desde ollama.com y luego, por ejemplo, `ollama pull qwen3:8b` en una terminal.
- **Probar conexión** y **Desconectar** aparecen junto a cada IA conectada. Desconectar borra también su clave guardada.

```
hitos mcp cocina.hitos                                  # servidor MCP por stdio para Claude Code, Claude Desktop o Hermes
hitos mcp cocina.hitos --http 127.0.0.1:7400            # por HTTP, con token
hitos trigger add cocina.hitos --receta fin-se-atrasa --dias 3 --agente planificador
hitos proposals list cocina.hitos
hitos proposals show cocina.hitos 1                     # cambios, razones e impacto real calculado por el motor
hitos proposals accept cocina.hitos 1                   # se aplica como cualquier cambio: se puede deshacer
hitos proposals reject cocina.hitos 1 --motivo "No hay segundo equipo"
```

Los agentes también se configuran a mano: para todos los planes en tu carpeta de configuración (`connectors.json`, ver arriba), o solo para un plan en `.hitos-runtime/<proyecto>/connectors.json`, que manda si los dos usan el mismo nombre. Una clave se nombra con `tokenEnv` (una variable de entorno) o `credential` (una entrada del almacén de credenciales del sistema):

```json
{
  "local":        {"type": "llm", "api": "ollama", "model": "qwen3:8b", "timeoutSeconds": 900},
  "openai":       {"type": "llm", "url": "https://api.openai.com/v1", "model": "gpt-5-mini", "tokenEnv": "OPENAI_API_KEY"},
  "anthropic":    {"type": "llm", "api": "anthropic", "model": "claude-sonnet-5-5", "tokenEnv": "ANTHROPIC_API_KEY"},
  "planificador": {"type": "claude", "command": "claude", "mcp": true, "timeoutSeconds": 600},
  "hermes":       {"type": "hermes", "command": "hermes", "timeoutSeconds": 600},
  "openclaw":     {"type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN"},
  "mi-agente":    {"type": "agent-cli", "command": "python", "args": ["C:/agentes/planificador.py"]},
  "remoto":       {"type": "agent-http", "url": "https://agentes.empresa/planificar", "tokenEnv": "AGENTE_TOKEN"},
  "erp":          {"type": "command", "program": "C:/erp/avisar.exe", "args": ["--evento", "{0}", "{1}"]}
}
```

- **Qué tipo elegir:** `llm` llama directamente a un modelo, sin marco de agentes: sirve para cualquier API compatible con OpenAI (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) y para la API de Anthropic. `claude`, `hermes` y `openclaw` lanzan esos motores de agentes, que además pueden consultar el plan por MCP. `agent-cli` y `agent-http` son para un agente propio.
- **Ollama:** usa `"api": "ollama"` (por defecto en `http://127.0.0.1:11434`). Así Hitos pide a Ollama el contexto que necesita la tarea (Ollama, si no se le dice, usa uno corto y recorta las instrucciones) y fuerza la respuesta al formato del contrato, de modo que incluso un modelo de 8B responde bien. Con `qwen3:8b`, una revisión tarda unos 30 s. Si otros programas usan el mismo Ollama, la petición espera su turno: deja un `timeoutSeconds` amplio. `options` se mezcla con lo que manda Hitos (p. ej. `{"options": {"temperature": 0}, "think": false}`).
- **Cómo montar un agente compatible:** está en `agentes/CONTRATO.md`, y las instrucciones que conviene darle, en `agentes/INSTRUCCIONES.md`.
- **Permisos:** los agentes y los programas locales son de riesgo alto y siempre esperan aprobación (`hitos approve`).

### Revisor con IA

Un **revisor** mira el plan entero: parte de la revisión determinista del motor (`hitos review`, §17), la explica y la prioriza, añade lo que solo ve quien entiende el proyecto (dependencias sin sentido, tareas típicas que faltan, nombres vagos o duplicados, estimaciones raras) y propone cómo recuperar los hitos en riesgo. Sirve cualquier agente, también un modelo local con `llm`: la tarea ya trae la revisión del motor en `context.review`.

```
hitos trigger add cocina.hitos --receta revisar-plan --agente local
hitos trigger add cocina.hitos --receta resumen-semanal --agente local --avisar correo
hitos trigger activate cocina.hitos TR-5                 # uno por uno, los cuatro triggers que crea la receta
hitos run cocina.hitos                                   # tras cambiar el fin, una fecha límite o la fecha de estado
hitos approve cocina.hitos <ejecución>
hitos run cocina.hitos
hitos proposals report cocina.hitos                      # el último informe; también sale en «proposals show»
```

- **Cuándo se lanza:** la receta crea cuatro triggers: cambia el fin del proyecto, cambia la fecha de estado (la actualización semanal, aunque no se mueva nada), una fecha límite entra en riesgo, o una nueva fecha de estado deja atrás el inicio previsto de una tarea. Si en un mismo `hitos run` pasan varias cosas, se hace una sola revisión.
- **Qué devuelve:** propuestas normales, que el motor recalcula y tú aceptas o rechazas, y un **informe**: resumen, hallazgos (`HIT-…` del motor, `AI-…` del revisor) y, con `resumen-semanal`, el resumen de la semana: titular, qué se movió, qué hay que decidir y qué tiene que mirar cada persona.
- **Envío:** con `--avisar`, `--api` o `--publicar`, el informe se envía en cuanto llega. Con un conector `outbox` queda en `.hitos-runtime/<proyecto>/outbox/`.
- **Nunca inventa fechas:** el revisor solo cita lo que calculó el motor, y el impacto de cada propuesta lo vuelve a calcular el motor.
- Instrucciones del revisor: `agentes/REVISOR.md`.

## 14. Importar y exportar

```
hitos convert plan-cliente.mpp -o plan.hitos              # MS Project (.mpp/.mpt) vía MPXJ: pip install mpxj (requiere Java)
hitos convert plan-cliente.xml -o plan.hitos              # MSPDI (XML de MS Project)
hitos convert obra.xlsx -o obra.hitos --inicio 2027-04-05 [--hoja Plan] [--calendario lun-vie-8-17]
hitos convert obra.csv -o obra.hitos --inicio 2027-04-05
hitos convert plan.hitos -o plan.xml                      # exportar a MS Project
hitos compare plan.hitos                                  # comparar con las fechas que traía MS Project
hitos progress-import plan.hitos avance-semana-12.xlsx    # columnas: id, %, falta, inicio real, fin real
```

**Excel y CSV.** Las columnas se reconocen por su encabezado, en español o en inglés:

| Columna | Qué hace |
| --- | --- |
| EDT / WBS / Nivel | Arma la jerarquía. Sin ellas, la jerarquía sale de la sangría del nombre |
| Nombre | Nombre de la tarea |
| Duración | Duración; 0 es un hito |
| Predecesoras | Con la sintaxis de MS Project; un número es una fila |
| Recursos | `Ana[50%]; Montajes SL` |
| Inicio, Costo fijo, % completado | Se trasladan tal cual |

Cada importación termina con un informe de lo trasladado, lo aproximado y lo perdido.

## 15. Recursos compartidos entre proyectos (Tomás = Tomi)

```
hitos pool new empresa.hitos-pool
hitos convert obra.csv -o obra.hitos --pool empresa.hitos-pool --interactivo
hitos resources match obra.hitos --pool empresa.hitos-pool                       # solo muestra sugerencias
hitos resources match obra.hitos --pool empresa.hitos-pool --proponer-mapa mapa.json
hitos resources match obra.hitos --pool empresa.hitos-pool --mapa mapa.json      # aplica tus decisiones
```

- **Cómo busca coincidencias:** compara por correo, nombre sin tildes ni mayúsculas, alias aprendidos, diminutivos (Tomi, Pepe, Paco, Chema…) y parecido. Las formas jurídicas (SL, S.A., GmbH) no cuentan.
- **Qué puedes decidir:** para cada recurso, si es uno que ya existe, uno nuevo o si se ignora.
- **Lo aprendido se guarda:** lo que decides queda como alias en el fondo, y la próxima importación lo propone con más seguridad.
- **Nunca une dos recursos sin preguntar,** salvo que coincida el correo, porque mezclar a dos personas falsearía su carga.

## 16. Compartir un plan

**Qué viaja en un `.hitos`:** el plan entero, es decir tareas, fechas, relaciones, calendarios, recursos (con correo, empresa y tarifas), asignaciones, costos, notas, avance, líneas base, triggers, extensiones (como los datos de MS Project) y `computed`, el cálculo guardado, que también lleva los costos por tarea y por recurso. **Lo que nunca viaja:** credenciales y direcciones de conectores (`.hitos-runtime/`), el estado del runtime y el historial (`.hitos-history/`).

Para mandar el plan a un cliente o a un subcontratista sin los datos internos, haz una copia:

```
hitos share cocina.hitos -o cocina-cliente.hitos                       # quita lo sensible por defecto
hitos share cocina.hitos -o cocina-cliente.hitos --sin avance,recursos # además, el avance y los nombres
hitos share cocina.hitos -o cocina-cliente.hitos --mantener notas      # por defecto, salvo las notas
hitos share cocina.hitos -o cocina-cliente.hitos --todo                # todas las categorías
hitos share cocina.hitos -o cocina-cliente.html --html --wasm dist/hitos.wasm   # visor que se abre sin el programa
```

| Categoría | Qué quita | Por defecto |
| --- | --- | --- |
| `costos` | Tarifas, costos fijos y reales, importes de asignación, costos de línea base, moneda y todos los costos de `computed` | Sí |
| `emails` | Correos | Sí |
| `empresa` | Empresa y grupo de los recursos | Sí |
| `notas` | Notas, descripciones y motivos de las relaciones | Sí |
| `triggers` | Triggers | Sí |
| `extensiones` | Extensiones, incluidos los identificadores de MS Project | Sí |
| `lineas-base` | Líneas base y la línea base activa | No |
| `avance` | Inicio y fin reales, % completado, duración pendiente y fecha de estado | No |
| `recursos` | Nombres e ids de recursos: pasan a «Recurso 1» y «R1»; las asignaciones se mantienen | No |

- **El original no cambia,** y la copia no puede tener el mismo nombre que el original.
- **La copia se recalcula:** `computed` es nuevo y sin costos, y la copia se abre como cualquier plan.
- **Sin el avance, las fechas pueden cambiar:** la copia muestra el plan como si nada hubiera empezado, y el informe dice cuántos elementos se mueven.
- **El informe** dice qué se quitó, qué se conserva (por ejemplo, «Se conserva. Líneas base: 1 línea base») y qué queda visible: tareas, hitos, fechas y, salvo con `recursos`, los nombres de los recursos. Avisa también si queda algún texto con forma de correo, por ejemplo en el nombre de una tarea.
- **En el navegador:** el botón **Compartir…** abre las mismas categorías y descarga `<plan>-compartir.hitos`. En el archivo HTML autónomo se puede descargar además una copia HTML.

## 17. Revisar el plan

`hitos review` revisa el plan como lo haría un planificador con experiencia: es exacto y no usa IA. Sale con 0 aunque encuentre cosas; con 1 solo si el plan no se puede calcular.

```
hitos review cocina.hitos                              # hallazgos agrupados por categoría
hitos review cocina.hitos --solo seguimiento --min aviso
hitos review cocina.hitos --json                       # para otros programas y agentes
```

Cada hallazgo trae un código, la gravedad (error, aviso, nota), la tarea, un mensaje, una sugerencia y, en `data` (con `--json`), los números: días, holgura, % esperado e informado.

| Categoría | Qué mira | Códigos |
| --- | --- | --- |
| Estructura | Tareas sin predecesora (salvo la primera actividad) o sin sucesora (salvo la que cierra el proyecto); duraciones de más de 20 días; restricciones rígidas (debe comenzar/terminar el, no comenzar/terminar después del); desfases de más de 10 días y adelantos; hitos de pago sin fecha límite; nombres repetidos bajo el mismo resumen; relaciones en resúmenes | `HIT-Q021`, `Q020`, `V001`–`V007` |
| Programación | Holgura negativa (error); tareas casi críticas (menos de 2 días de holgura); fechas límite incumplidas o con menos de 2 días de margen; fin del proyecto posterior a la línea base | `HIT-C010`, `V010`–`V013` |
| Recursos | Tareas sin recurso (si el plan tiene recursos); recursos sobreasignados; asignaciones en días en que el recurso no está disponible | `HIT-V020`, `Q040`, `V021` |
| Seguimiento | Con fecha de estado: debería haber comenzado o terminado; % completado por debajo o por encima de lo esperado (más de 25 puntos). Con línea base: tareas en curso cuyo fin se atrasa e hitos que se atrasan más de 5 días | `HIT-V030`–`V035` |

- **Lo previsto** es la línea base; sin ella, el plan calculado sin la fecha de estado (dónde estaría cada tarea si nada se hubiera retrasado).
- **Muchos hallazgos iguales** (más de 10 del mismo código) se agrupan en uno con la lista de tareas, para que un plan grande no dé cientos de líneas.
- **Umbrales propios:** en el archivo, `"project": {"review": {"maxDurationDays": 30, "nearCriticalDays": 3, "ignore": ["HIT-V007"]}}`. Las claves: `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`.
- **En el navegador:** el botón **Revisión** de la barra superior muestra cuántos errores y avisos hay; al pulsarlo se abre el panel con los hallazgos por categoría y un filtro por gravedad. Un clic en una tarea la elige y la muestra en el Gantt. La revisión se repite sola después de cada cambio.
- **Para la IA:** el revisor con IA (§13) parte de esta revisión, que le llega en `context.review`.
