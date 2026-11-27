// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
//! Trigger simulation: what each rule would do for a batch of events, without sending or modifying anything.
//! Activation, approvals, credentials and runs live in the runtime, not here.

use crate::hash::input_hash;
use cel::{Context, Program};
use serde_json::{json, Value};

/// Default risk of each action; `None` = unknown action.
fn risk(action: &str) -> Option<&'static str> {
    Some(match action {
        "event.publish" | "plan.propose" => "low",
        "email.send" | "webhook.call" => "medium",
        "agent.run" | "plan.apply" | "command.run" => "high",
        _ => return None,
    })
}

/// Compiles a condition; the error is the diagnostic text.
pub fn compile(expr: &str) -> Result<Program, String> {
    Program::compile(expr).map_err(|e| e.to_string())
}

/// Looks up `a.b.c` in the condition variables.
fn lookup<'a>(vars: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(vars, |v, k| v.get(k.trim()))
}

/// Template: `{{item.name}}` is replaced by the value; code is never executed.
fn render(v: &Value, vars: &Value) -> Value {
    match v {
        Value::String(s) => {
            let mut out = String::new();
            let mut rest = s.as_str();
            while let Some(a) = rest.find("{{") {
                let Some(b) = rest[a..].find("}}") else { break };
                out.push_str(&rest[..a]);
                match lookup(vars, &rest[a + 2..a + b]) {
                    Some(Value::String(x)) => out.push_str(x),
                    Some(Value::Null) | None => {}
                    // 8.0 is written 8: a message does not show empty decimals.
                    Some(Value::Number(n)) if n.as_f64().is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e15) => {
                        out.push_str(&(n.as_f64().unwrap() as i64).to_string())
                    }
                    Some(x) => out.push_str(&x.to_string()),
                }
                rest = &rest[a + b + 2..];
            }
            out.push_str(rest);
            Value::String(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| render(x, vars)).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), render(x, vars))).collect()),
        other => other.clone(),
    }
}

fn evaluate(expr: &str, vars: &Value, lang: crate::i18n::Lang) -> Result<bool, String> {
    let program = compile(expr)?;
    let mut ctx = Context::default();
    for k in ["event", "item", "project"] {
        ctx.add_variable(k, &vars[k]).map_err(|e| e.to_string())?;
    }
    match program.execute(&ctx) {
        Ok(cel::Value::Bool(b)) => Ok(b),
        Ok(other) => Err(crate::msg!("trigger.not_boolean", value = format!("{other:?}")).render(lang)),
        Err(e) => Err(e.to_string()),
    }
}

/// Activations a batch of events would produce on plan `doc` (the new state).
/// Each activation carries an idempotency key: repeating the simulation gives the same keys.
/// `lang` is the language of the blocking reasons (`reason`).
pub fn simulate(doc: &Value, events: &[Value], lang: crate::i18n::Lang) -> Vec<Value> {
    let revision = input_hash(doc);
    let mut out = vec![];
    for tr in doc["triggers"].as_array().into_iter().flatten() {
        let id = tr["id"].as_str().unwrap_or("");
        let on = &tr["on"];
        for ev in events {
            if on["event"] != ev["type"] || (!on["target"].is_null() && on["target"] != ev["subject"]) {
                continue;
            }
            let vars = json!({"event": ev, "item": ev["data"]["item"], "project": doc["project"]});
            let mut act = json!({"trigger": id, "event": {"id": ev["id"], "type": ev["type"], "subject": ev["subject"]}});
            let cond = tr["if"].as_str().map_or(Ok(true), |e| evaluate(e, &vars, lang));
            match cond {
                Err(e) => {
                    act["status"] = json!("blocked");
                    act["reason"] = json!(e);
                }
                Ok(false) => act["status"] = json!("skipped"),
                Ok(true) => {
                    let mut approval = tr["approval"]["required"].as_bool().unwrap_or(false);
                    let mut actions = vec![];
                    let mut unknown = None;
                    for a in tr["do"].as_array().into_iter().flatten() {
                        let name = a["action"].as_str().unwrap_or("");
                        let r = risk(name);
                        if r.is_none() {
                            unknown = Some(name.to_string());
                        }
                        // High risk requires approval unless the administrator sets another policy.
                        approval |= r == Some("high");
                        let mut x = json!({"action": name, "connector": a["connector"], "risk": r});
                        if !a["input"].is_null() {
                            x["input"] = render(&a["input"], &vars);
                        }
                        actions.push(x);
                    }
                    if let Some(u) = unknown {
                        act["status"] = json!("blocked");
                        act["reason"] = json!(crate::msg!("trigger.unknown_action", action = u).render(lang));
                    } else {
                        act["status"] = json!(if approval { "awaiting_approval" } else { "pending" });
                    }
                    act["actions"] = json!(actions);
                }
            }
            let key = input_hash(&json!([id, ev["id"], revision]));
            act["idempotencyKey"] = json!(&key["sha256:".len()..][..32]);
            out.push(act);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(delta: f64) -> Value {
        json!({"id": "e1", "type": "hitos.item.finish_changed", "subject": "D",
            "data": {"before": "2027-01-18T17:00", "after": "2027-01-25T17:00", "deltaDays": delta,
                "item": {"id": "D", "type": "milestone", "name": "Diseño aprobado", "class": "payment"}}})
    }

    fn doc(cond: &str, action: &str) -> Value {
        json!({"project": {"id": "p"}, "triggers": [{"id": "TR", "on": {"event": "hitos.item.finish_changed"}, "if": cond,
            "do": [{"action": action, "connector": "c", "input": {"subject": "{{item.name}} se mueve {{event.data.deltaDays}} d"}}]}]})
    }

    #[test]
    fn condicion_del_ejemplo_de_la_especificacion() {
        let c = "item.class == 'payment' && event.data.deltaDays > 3";
        let a = simulate(&doc(c, "email.send"), &[ev(5.0)], crate::i18n::Lang::Es);
        assert_eq!(a[0]["status"], "pending");
        assert_eq!(a[0]["actions"][0]["input"]["subject"], "Diseño aprobado se mueve 5 d");
        assert_eq!(simulate(&doc(c, "email.send"), &[ev(2.0)], crate::i18n::Lang::Es)[0]["status"], "skipped");
    }

    #[test]
    fn riesgo_alto_pide_aprobacion_y_lo_desconocido_bloquea() {
        assert_eq!(simulate(&doc("true", "agent.run"), &[ev(5.0)], crate::i18n::Lang::Es)[0]["status"], "awaiting_approval");
        assert_eq!(simulate(&doc("true", "shell.exec"), &[ev(5.0)], crate::i18n::Lang::Es)[0]["status"], "blocked");
        assert_eq!(simulate(&doc("item.class ==", "email.send"), &[ev(5.0)], crate::i18n::Lang::Es)[0]["status"], "blocked");
        assert_eq!(simulate(&doc("1 + 1", "email.send"), &[ev(5.0)], crate::i18n::Lang::Es)[0]["status"], "blocked");
    }

    #[test]
    fn la_clave_de_idempotencia_es_estable() {
        let d = doc("true", "email.send");
        assert_eq!(simulate(&d, &[ev(5.0)], crate::i18n::Lang::Es)[0]["idempotencyKey"], simulate(&d, &[ev(5.0)], crate::i18n::Lang::Es)[0]["idempotencyKey"]);
    }
}
