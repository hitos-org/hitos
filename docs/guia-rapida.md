# Guía rápida de Hitos

Para quien viene de MS Project y trabaja en el navegador. Todo se guarda solo y se puede deshacer (Ctrl+Z). La guía completa, con los comandos, está en `docs/guia-de-uso.md`.

## Empezar

- Doble clic en `hitos.exe`: se abre la pantalla de inicio en el navegador. Para salir, botón **Salir** o cerrar la ventana negra.
- **Plan nuevo**: nombre, fecha de inicio, horario laborable, moneda y, si quieres, otro plan o una plantilla como base.
- **Mis planes**: abrir, renombrar, duplicar, guardar como plantilla o eliminar (va a «Eliminados recientemente» y se puede recuperar). Se ve el fin de cada plan, su atraso frente a la línea base y si alguien lo está editando.
- **Importar**: un XML de MS Project (Archivo › Guardar como › Formato XML), o una tabla de Excel o CSV con nombre y duración.

## De MS Project a Hitos

| En MS Project | En Hitos |
| --- | --- |
| Escribir en la tabla, Insertar, Supr | Igual. La fila vacía del final crea tareas |
| Aplicar sangría (Alt+Mayús+→) | Tab sobre el nombre, o el botón Sangrar |
| Vincular tareas (Ctrl+F2) | Igual; también arrastrando el círculo que sale al final de una barra |
| Información de la tarea (Mayús+F2) | Igual; también doble clic en el número de fila |
| Nombres de los recursos `Ana[50%]` | Igual, o doble clic en la celda para el selector con filtros |
| Uso de recursos | Botón **Uso de recursos**, junto a **Gantt** |
| Redistribuir todo | **Redistribuir recursos** en el panel Recursos |
| Establecer línea base | Panel **Líneas base** |
| Actualizar proyecto | Fecha de estado y **Actualizar hasta** en la barra |
| Gantt de seguimiento, línea de progreso | Fila **Mostrar**: línea base, línea de progreso |
| Escala de tiempo | Fila **Mostrar**: Escala de tiempo |
| Tarea periódica | Botón **Tarea periódica…** |
| Buscar (Ctrl+B) | Ctrl+F |
| Copiar y pegar tareas | Ctrl+C / Ctrl+V, también entre planes |
| Notas | Panel de la derecha o Información de la tarea |
| Imprimir, guardar como XML | **Imprimir**; **Exportar** (MS Project, CSV, .hitos) |

## Editar rápido

- Escribir sobre una celda la edita; Enter baja, Tab pasa a la siguiente.
- Pegar varias líneas de Excel sobre un nombre crea una tarea por línea (con la duración si va en la segunda columna).
- Arrastrar una barra mueve su inicio; su borde derecho cambia el fin. Arrastrar el número de fila mueve la fila.
- Ctrl+D copia el valor de la primera fila elegida en las demás; Ctrl+Enter aplica lo que escribes a todas las elegidas.
- Clic en la cabecera de una columna ordena; el cuadro **Filtrar…** deja solo las filas que contienen un texto.
- Clic derecho en una fila: insertar, copiar, cortar, pegar, sangrar, vincular, recursos, información.
- F1: todos los atajos de teclado.

## Recursos

- Grupo o departamento de cada persona en el panel Recursos; el selector filtra por grupo, propios o externos y disponibles en esas fechas.
- Un supervisor se asigna a la fase entera: trabaja ese porcentaje durante todo el lapso de la fase.
- **Uso de recursos**: cada persona por días, semanas o meses; en rojo donde pasa de su capacidad.
- **Semanal**: las tareas de esta semana y la siguiente con quién la hace, su responsable y su estado (terminada, en curso, atrasada, en espera, bloqueada); por responsable o por recurso, un borrador de correo para cada uno.

## Seguimiento

- Pon la **fecha de estado** y el **% completado** de cada tarea; **Actualizar hasta** marca lo que debería estar hecho.
- Con fecha de estado y línea base con costos, la tarjeta **Valor ganado** muestra SPI, CPI y la estimación al finalizar.
- **Revisión** señala tareas sin sucesora, recursos sobreasignados, fechas en riesgo y más.

## Guardar y compartir

- Cada cambio se guarda en el archivo `.hitos`. **Historial** muestra todos los cambios, quién y cuándo, y permite volver a una versión o compararla.
- **Compartir…** descarga una copia sin datos sensibles (costos, correos, notas).
- **Informe de estado** prepara un resumen para imprimir o guardar en PDF.
