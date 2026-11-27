// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Small JSON Schema (2020-12) validator covering the keywords used in schema/*.json.
// Enough for tests; not a general implementation (no remote $ref, formats or dynamic refs).
const KNOWN = new Set([
  "$schema", "$id", "$defs", "$ref", "$comment", "title", "description", "examples", "default", "deprecated",
  "type", "enum", "const", "properties", "patternProperties", "additionalProperties", "required", "items",
  "prefixItems", "minItems", "maxItems", "uniqueItems", "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum",
  "minLength", "maxLength", "pattern", "oneOf", "anyOf", "allOf", "not", "if", "then", "else",
  "minProperties", "maxProperties", "propertyNames", "format",
]);

const typeOf = (v) => (v === null ? "null" : Array.isArray(v) ? "array" : Number.isInteger(v) ? "integer" : typeof v);
const isType = (v, t) => t === typeOf(v) || (t === "number" && typeof v === "number");
const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);

export function validator(root) {
  const resolve = (ref) => {
    if (!ref.startsWith("#")) throw new Error(`Remote $ref not supported: ${ref}`);
    return ref.slice(1).split("/").filter(Boolean).reduce((o, k) => o[k.replace(/~1/g, "/").replace(/~0/g, "~")], root);
  };
  function check(s, v, path, errs) {
    if (s === true) return;
    if (s === false) return void errs.push(`${path || "/"}: not allowed`);
    for (const k of Object.keys(s)) if (!KNOWN.has(k)) throw new Error(`Keyword not supported by the test validator: ${k}`);
    const err = (m) => errs.push(`${path || "/"}: ${m}`);
    if (s.$ref) check(resolve(s.$ref), v, path, errs);
    if (s.type) {
      const ts = [].concat(s.type);
      if (!ts.some((t) => isType(v, t))) return err(`expected ${ts.join("|")}, got ${typeOf(v)}`);
    }
    if (s.enum && !s.enum.some((e) => equal(e, v))) err(`${JSON.stringify(v)} not in ${JSON.stringify(s.enum)}`);
    if ("const" in s && !equal(s.const, v)) err(`expected ${JSON.stringify(s.const)}`);
    if (typeof v === "string") {
      if (s.pattern && !new RegExp(s.pattern, "u").test(v)) err(`${JSON.stringify(v)} does not match ${s.pattern}`);
      if (s.minLength !== undefined && [...v].length < s.minLength) err(`shorter than ${s.minLength}`);
      if (s.maxLength !== undefined && [...v].length > s.maxLength) err(`longer than ${s.maxLength}`);
    }
    if (typeof v === "number") {
      if (s.minimum !== undefined && v < s.minimum) err(`${v} < ${s.minimum}`);
      if (s.maximum !== undefined && v > s.maximum) err(`${v} > ${s.maximum}`);
      if (s.exclusiveMinimum !== undefined && v <= s.exclusiveMinimum) err(`${v} <= ${s.exclusiveMinimum}`);
      if (s.exclusiveMaximum !== undefined && v >= s.exclusiveMaximum) err(`${v} >= ${s.exclusiveMaximum}`);
    }
    if (Array.isArray(v)) {
      const pre = s.prefixItems || [];
      pre.forEach((p, i) => i < v.length && check(p, v[i], `${path}/${i}`, errs));
      if (s.items !== undefined) v.slice(pre.length).forEach((x, i) => check(s.items, x, `${path}/${i + pre.length}`, errs));
      if (s.minItems !== undefined && v.length < s.minItems) err(`fewer than ${s.minItems} items`);
      if (s.maxItems !== undefined && v.length > s.maxItems) err(`more than ${s.maxItems} items`);
      if (s.uniqueItems && new Set(v.map((x) => JSON.stringify(x))).size !== v.length) err("items not unique");
    }
    if (v && typeof v === "object" && !Array.isArray(v)) {
      for (const r of s.required || []) if (!(r in v)) err(`missing ${r}`);
      for (const [k, x] of Object.entries(v)) {
        let seen = false;
        if (s.properties && k in s.properties) {
          seen = true;
          check(s.properties[k], x, `${path}/${k}`, errs);
        }
        for (const [p, ps] of Object.entries(s.patternProperties || {})) {
          if (new RegExp(p, "u").test(k)) {
            seen = true;
            check(ps, x, `${path}/${k}`, errs);
          }
        }
        if (!seen && s.additionalProperties !== undefined) check(s.additionalProperties, x, `${path}/${k}`, errs);
        if (s.propertyNames) check(s.propertyNames, k, `${path}/${k}`, errs);
      }
      const n = Object.keys(v).length;
      if (s.minProperties !== undefined && n < s.minProperties) err(`fewer than ${s.minProperties} properties`);
      if (s.maxProperties !== undefined && n > s.maxProperties) err(`more than ${s.maxProperties} properties`);
    }
    const sub = (x) => {
      const e = [];
      check(x, v, path, e);
      return e;
    };
    for (const a of s.allOf || []) errs.push(...sub(a));
    if (s.anyOf && !s.anyOf.some((a) => sub(a).length === 0)) err("matches none of anyOf");
    if (s.oneOf) {
      const n = s.oneOf.filter((a) => sub(a).length === 0).length;
      if (n !== 1) err(`matches ${n} of oneOf (expected 1)`);
    }
    if (s.not && sub(s.not).length === 0) err("matches not");
    if (s.if !== undefined) {
      const branch = sub(s.if).length === 0 ? s.then : s.else;
      if (branch !== undefined) errs.push(...sub(branch));
    }
  }
  return (value) => {
    const errs = [];
    check(root, value, "", errs);
    return errs;
  };
}
