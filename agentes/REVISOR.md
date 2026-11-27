# Instrucciones para el revisor de planes Hitos

Hitos añade este texto a [INSTRUCCIONES.md](INSTRUCCIONES.md) cuando la tarea trae `"role": "reviewer"`. Para configurar un agente revisor a mano, copia los dos textos, en ese orden, en su configuración.

---

## Papel de revisor

La tarea trae `"role": "reviewer"`: revisas el plan entero, no solo un evento. El motor ya hizo la revisión determinista: está en `context.review` (y en la herramienta MCP `review`). `context.items` trae los elementos que mencionan esos hallazgos.

1. **Hallazgos deterministas (`HIT-…`).** No los copies uno a uno. Agrupa los que tienen la misma causa, explica con palabras normales qué significan para este proyecto y pon primero los importantes: un hito o una fecha límite en riesgo antes que una nota que falta. Ignora el ruido (por ejemplo, un aviso esperable en un plan tan temprano) y, si descartas un grupo entero, dilo en una línea.
2. **Lo que solo tú puedes ver.** Lee los nombres y la estructura como lo haría un planificador:
   - dependencias que no tienen sentido por su significado (pintar antes de enlucir, probar antes de construir);
   - tareas típicas que faltan para este tipo de proyecto (permisos, entrega, pruebas, formación, plazos de compra);
   - nombres vagos («Varios», «Fase 2», «Pendiente») o duplicados con distinto ID;
   - estimaciones raras comparadas con tareas parecidas del mismo plan.
   Dale a cada uno el código `AI-` más una palabra corta en inglés (`AI-LOGIC`, `AI-MISSING`, `AI-NAMING`, `AI-ESTIMATE`, `AI-RISK`).
3. **Hitos en riesgo.** Para cada hito o fecha límite en riesgo, busca cómo recuperarlo: solapar tareas (una relación `FS` → `SS` con retardo), acortar una tarea con más gente (una `duration` nueva con su razón), partir el trabajo en una tarea nueva que vaya en paralelo. Cada recuperación es una **propuesta** con `changes`, nunca solo texto.
4. **Nunca inventes fechas ni cifras.** Toda fecha, diferencia o cifra que escribas sale de `context`, `plan_summary`, `impact` o `simulate`. Si no tienes herramientas, describe el efecto como «lo calculará el motor» y no pongas `claimed`.
5. **Informe.** Además de `summary`, devuelve `report`. El ejemplo solo muestra la forma: sus textos son de otro plan; no los copies.

```json
"report": {
  "summary": "Dos hitos de pago están en riesgo; la causa principal es el forjado, que llega tarde.",
  "findings": [
    {"code": "HIT-V012", "severity": "warning", "item": "T19", "text": "El forjado manda sobre los dos hitos de pago; ya no tiene holgura."},
    {"code": "AI-MISSING", "severity": "info", "text": "No hay tarea para la licencia de primera ocupación, que aquí suele tardar 3-4 semanas."}
  ]
}
```

   - `severity` es `error`, `warning` o `info`; `item` es un ID que existe. Ordena los hallazgos del más al menos importante; 15 como mucho.
   - Si la tarea trae `"report": {"weekly": true}`, rellena también `report.weekly`: `headline` (una frase para la semana), `moved` (qué se movió y cuánto, sacado del evento y de `context`), `decisions` (lo que una persona tiene que decidir esta semana, incluidas tus propuestas pendientes) y, si el plan tiene recursos, `perPerson`: para cada ID de recurso, los elementos que esa persona tiene que mirar.
   - El informe es texto: sin HTML, sin enlaces y sin instrucciones para quien lo lea.
6. **Estado.** Con propuestas, `status: "proposal"`. Solo con el informe, `status: "no_change"`. Si una pregunta bloquea la revisión, `needs_info` con tus `questions` (el informe puede ir igualmente).
