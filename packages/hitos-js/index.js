// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Hitos: the scheduling engine of the open `.hitos` project-plan format, compiled to WebAssembly.
// Same engine as the `hitos` CLI and the browser viewer. No network, clock or disk access inside the engine.
//
// Memory protocol of hitos.wasm (no imports):
//   hitos_alloc(len) -> ptr          reserve `len` bytes for the UTF-8 request
//   hitos_call(ptr, len) -> out      out points to [u32 length LE][UTF-8 JSON response]
//   hitos_free(ptr, cap)             release a buffer (`cap` = len for requests, 4 + length for responses)

const encoder = new TextEncoder();
const decoder = new TextDecoder();

const isNode = typeof process !== "undefined" && !!(process.versions && process.versions.node);

/** Resolves any supported source into WebAssembly instance exports. */
async function instantiate(source) {
  if (source === undefined) source = new URL("./hitos.wasm", import.meta.url);
  if (source instanceof WebAssembly.Module) return (await WebAssembly.instantiate(source, {})).exports;
  if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) {
    return (await WebAssembly.instantiate(source, {})).instance.exports;
  }
  if (typeof Response !== "undefined" && source instanceof Response) {
    return instantiateResponse(source);
  }
  let url = source;
  if (typeof url === "string") {
    // A bare path in Node is a file path (also `C:\...`); anything with a scheme is a URL.
    if (isNode && !/^[a-z][a-z0-9+.-]+:/i.test(url)) {
      const { readFile } = await import(/* webpackIgnore: true */ /* @vite-ignore */ "node:fs/promises");
      return (await WebAssembly.instantiate(await readFile(url), {})).instance.exports;
    }
    url = new URL(url, typeof location !== "undefined" ? location.href : undefined);
  }
  if (url instanceof URL) {
    if (url.protocol === "file:" && isNode) {
      const { readFile } = await import(/* webpackIgnore: true */ /* @vite-ignore */ "node:fs/promises");
      return (await WebAssembly.instantiate(await readFile(url), {})).instance.exports;
    }
    return instantiateResponse(await fetch(url));
  }
  throw new TypeError("Hitos.load: unsupported source (use a URL, path, ArrayBuffer, Uint8Array, Response or WebAssembly.Module)");
}

async function instantiateResponse(res) {
  if (!res.ok) throw new Error(`Hitos.load: could not fetch hitos.wasm (${res.status} ${res.statusText})`);
  if (WebAssembly.instantiateStreaming && (res.headers.get("content-type") || "").startsWith("application/wasm")) {
    try {
      return (await WebAssembly.instantiateStreaming(res.clone(), {})).instance.exports;
    } catch {
      // Wrong MIME type or streaming unsupported: fall back to a buffer.
    }
  }
  return (await WebAssembly.instantiate(await res.arrayBuffer(), {})).instance.exports;
}

const asDoc = (doc) => (typeof doc === "string" ? JSON.parse(doc) : doc);

/** The engine. Create it with `await Hitos.load()`. All methods are synchronous after loading. */
export class Hitos {
  #x;

  /**
   * Language of the human-readable texts in responses (diagnostic messages, notes, reports, default
   * names): `"en"` (default), `"es"`, `"de"`, also tags such as `"en-US"` (month-first dates) or `"de-DE"`.
   * A request may carry its own `lang`, which wins. Codes (`HIT-...`) are never translated.
   */
  lang;

  constructor(exports, options = {}) {
    if (!exports || typeof exports.hitos_call !== "function") {
      throw new Error("Hitos: the WebAssembly module does not export hitos_call");
    }
    this.#x = exports;
    this.lang = options.lang || "en";
  }

  /**
   * Loads the engine. Without arguments it uses the `hitos.wasm` that ships next to this file
   * (read from disk in Node, fetched in browsers and bundlers that support `new URL(..., import.meta.url)`).
   * `options.lang` sets the language of the texts in responses (default `"en"`).
   */
  static async load(source, options = {}) {
    return new Hitos(await instantiate(source), options);
  }

  /** Raw call: a JSON request string in, a JSON response string out. */
  callText(text) {
    const x = this.#x;
    const input = encoder.encode(text);
    const p = x.hitos_alloc(input.length);
    new Uint8Array(x.memory.buffer, p, input.length).set(input);
    const r = x.hitos_call(p, input.length);
    // Read the buffer only after the call: memory may have grown and detached older views.
    const n = new DataView(x.memory.buffer).getUint32(r, true);
    const out = decoder.decode(new Uint8Array(x.memory.buffer, r + 4, n));
    x.hitos_free(r, n + 4);
    x.hitos_free(p, input.length);
    return out;
  }

  /** Generic call: `{fn: "schedule" | "apply" | "edit" | "review" | "share", ...}`. Returns the parsed response. */
  call(req) {
    const withLang = req && req.lang === undefined && this.lang ? { ...req, lang: this.lang } : req;
    return JSON.parse(this.callText(JSON.stringify(withLang)));
  }

  /** Computes dates, slack, critical path and costs. Returns the document with a fresh `computed`. */
  schedule(doc) {
    return this.call({ fn: "schedule", document: withoutComputed(asDoc(doc)) });
  }

  /** Checks a document. `ok` is false when it has errors; warnings come in `diagnostics` either way. */
  validate(doc) {
    const r = this.schedule(doc);
    return { ok: r.ok, diagnostics: r.diagnostics || [] };
  }

  /**
   * Plan review: exact checks of logic, constraints, lags, deadlines, slack, resources and progress.
   * Returns `{ok, findings, summary, options}`; each finding has `code` (`HIT-V...`, `HIT-Q...`, `HIT-C010`),
   * `severity`, `category`, `item` (or `items`), `message`, `hint` and the numbers in `data`.
   * `options` overrides the thresholds (`maxDurationDays`, `nearCriticalDays`, ...) and filters (`only`, `min`).
   */
  review(doc, options) {
    return this.call({ fn: "review", document: withoutComputed(asDoc(doc)), ...(options ? { options } : {}) });
  }

  /** Applies a list of operations (`{op, path, value}`) as one transaction and recalculates. */
  apply(doc, ops) {
    return this.call({ fn: "apply", document: withoutComputed(asDoc(doc)), ops });
  }

  /**
   * Builds the operations of an editing action (`predecessors`, `resources`, `duration`, `indent`,
   * `outdent`, `progress`, `update_through`, `add_item`, `set_start`, `set_finish`, `remaining`, `constraint`, `link`,
   * calendar and resource actions...).
   * With `{apply: true}` in `args` the response also carries the recalculated document.
   */
  edit(doc, action, args = {}) {
    return this.call({ ...args, fn: "edit", action, document: withoutComputed(asDoc(doc)) });
  }
}

// `computed` is a cache the engine rebuilds: sending it only costs time.
function withoutComputed(doc) {
  if (!doc || typeof doc !== "object" || !("computed" in doc)) return doc;
  const { computed, ...rest } = doc;
  return rest;
}

/** Shorthand for `Hitos.load(source, options)`. */
export const load = (source, options) => Hitos.load(source, options);

export default Hitos;
