// Copyright (c) 2026 Henry Rasenack <info@hitos.org>
// SPDX-License-Identifier: BUSL-1.1
// Part of Hitos. Free to use, also in businesses; selling it or products built on it
// requires a commercial license. Keep this notice. See LICENSE and NOTICE.
// Types for the `.hitos` document (format 0.1) and the engine API.
// The format preserves fields it does not know, so every object also accepts extra properties.

/** `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM` (local time of the project, no zone offset). */
export type Instant = string;
/** ISO 8601 duration in working time: `P5D`, `PT4H`, `P1DT2H30M`. */
export type Duration = string;
/** Working shift `HH:MM-HH:MM`. */
export type Shift = string;
/** `1` = 100 %, or a text such as `"50%"`. */
export type Units = number | string;

export interface Project {
  id?: string;
  name?: string;
  timezone?: string;
  start: Instant;
  /** Id of the default calendar. */
  calendar?: string;
  statusDate?: Instant;
  currency?: string;
  /** Id of the active baseline. */
  baseline?: string;
  [extra: string]: unknown;
}

export interface CalendarException {
  name?: string;
  date?: string;
  from?: Instant;
  to?: Instant;
  every?: "year";
  /** Working shifts of the exception; empty or missing means non-working. */
  shifts?: Shift[];
  [extra: string]: unknown;
}

export interface Calendar {
  id: string;
  name?: string;
  /** Calendar it inherits week, hours per day and exceptions from. */
  base?: string;
  /** Working weekdays, 1 = Monday ... 7 = Sunday. */
  workdays?: number[];
  shifts?: Shift[];
  /** Per-weekday shifts that override `shifts`; keys `"1"` to `"7"`. */
  week?: Partial<Record<"1" | "2" | "3" | "4" | "5" | "6" | "7", Shift[]>>;
  hoursPerDay?: number;
  holidays?: Instant[];
  exceptions?: CalendarException[];
  [extra: string]: unknown;
}

export type ConstraintType = "ASAP" | "ALAP" | "SNET" | "FNET" | "SNLT" | "FNLT" | "MSO" | "MFO";

export interface Item {
  id: string;
  type: "task" | "milestone" | "summary";
  name?: string;
  /** Id of the summary that contains this item. */
  parent?: string;
  calendar?: string;
  /** Required for tasks. */
  duration?: Duration;
  remainingDuration?: Duration;
  constraint?: { type: ConstraintType; date?: Instant; [extra: string]: unknown };
  deadline?: Instant;
  actualStart?: Instant;
  actualFinish?: Instant;
  percentComplete?: number;
  /** Free classification, e.g. `"payment"`, `"gate"`, `"contractual"`. */
  class?: string;
  fixedCost?: number;
  [extra: string]: unknown;
}

export interface Link {
  from: string;
  to: string;
  type?: "FS" | "SS" | "FF" | "SF";
  /** `P2D`, `-PT4H` or a percentage of the predecessor such as `"50%"`. */
  lag?: string;
  lagCalendar?: string;
  strength?: "hard" | "preferred" | "info";
  reason?: string;
  [extra: string]: unknown;
}

export interface Rate {
  from?: Instant;
  hour?: number;
  perUse?: number;
  perUnit?: number;
  [extra: string]: unknown;
}

export interface Resource {
  id: string;
  name?: string;
  type?: "work" | "material" | "cost";
  kind?: "internal" | "external";
  calendar?: string;
  maxUnits?: Units;
  availability?: { from?: Instant; to?: Instant; units: Units }[];
  rates?: Rate[];
  aliases?: string[];
  [extra: string]: unknown;
}

export interface Assignment {
  task: string;
  resource: string;
  /** Work resources. */
  units?: Units;
  /** Material resources. */
  quantity?: number;
  /** Cost resources. */
  amount?: number;
  [extra: string]: unknown;
}

export interface Trigger {
  id: string;
  on?: { event: string; [extra: string]: unknown };
  /** CEL condition. */
  if?: string;
  do?: { action: string; connector?: string; input?: unknown; [extra: string]: unknown }[];
  [extra: string]: unknown;
}

export interface Baseline {
  id: string;
  name?: string;
  items?: Record<string, { start?: Instant; finish?: Instant; duration?: Duration; cost?: number; [extra: string]: unknown }>;
  [extra: string]: unknown;
}

export type Driver =
  | { kind: "project_start" | "status_date" | "actual" }
  | { kind: "constraint"; type: ConstraintType }
  | { kind: "link"; from: string; type: "FS" | "SS" | "FF" | "SF" };

export interface ComputedItem {
  /** Row number (1-based, outline order): what interfaces show and what a typed number refers to. */
  row: number;
  start: Instant;
  finish: Instant;
  lateStart?: Instant;
  lateFinish?: Instant;
  totalSlackMinutes?: number;
  freeSlackMinutes?: number;
  totalSlackDays?: number;
  critical?: boolean;
  driver?: Driver;
  /** Work still to do, in working minutes of the item's calendar (0 when finished; the duration when not started). */
  remainingMinutes?: number;
  /** Started, unfinished task: the instant its remaining work resumes (§7.7). */
  resume?: Instant;
  summary?: boolean;
  cost?: number;
  actualCost?: number;
  remainingCost?: number;
  workHours?: number;
  assignments?: { resource: string; workHours: number; cost: number }[];
  baselineStart?: Instant;
  baselineFinish?: Instant;
  startVarianceDays?: number;
  finishVarianceDays?: number;
  baselineCost?: number;
  costVariance?: number;
  [extra: string]: unknown;
}

/** Cache written by the engine. Valid only while `inputHash` matches the rest of the document. */
export interface Computed {
  engine: string;
  inputHash: string;
  options: Record<string, unknown>;
  finish: Instant;
  baseline: string | null;
  baselineFinish: Instant | null;
  finishVarianceDays: number | null;
  criticalPath: string[];
  items: Record<string, ComputedItem>;
  calendars?: Record<string, unknown>;
  cost?: number;
  actualCost?: number;
  workHours?: number;
  currency?: string;
  baselineCost?: number;
  costVariance?: number;
  resources?: Record<string, { workHours: number; cost: number; peakPercent: number; overallocatedDays: number; firstOverallocation?: string }>;
  [extra: string]: unknown;
}

/** A `.hitos` document. */
export interface HitosDocument {
  /** Format version, `"0.1"`. */
  hitos: string;
  project: Project;
  calendars?: Calendar[];
  items: Item[];
  links?: Link[];
  resources?: Resource[];
  assignments?: Assignment[];
  baselines?: Baseline[];
  triggers?: Trigger[];
  views?: unknown[];
  extensions?: Record<string, unknown>;
  computed?: Computed;
  [extra: string]: unknown;
}

export interface Diagnostic {
  /** Stable code such as `HIT-C001`. */
  code: string;
  severity: "error" | "warning" | "info";
  /** JSON pointer into the document, or `""`. */
  path: string;
  message: string;
  [extra: string]: unknown;
}

/**
 * Edit operation. Paths address items, links and assignments by id:
 * `/items/T3/duration`, `/links/T1/T2`, `/assignments/T2/ana`, `/items/-` (append).
 */
export interface Operation {
  op: "add" | "remove" | "replace" | "move";
  path: string;
  value?: unknown;
  after?: string;
  parent?: string;
  [extra: string]: unknown;
}

export interface Failure {
  ok: false;
  diagnostics: Diagnostic[];
}

export type ScheduleResult = { ok: true; document: HitosDocument; diagnostics: Diagnostic[] } | Failure;

export type ReviewCategory = "structure" | "schedule" | "resources" | "tracking";
export type ReviewSeverity = "error" | "warning" | "info";

/** Thresholds and filters of the plan review. Thresholds may also come from `project.review` in the plan. */
export interface ReviewOptions {
  /** Tasks longer than this many working days (20). */
  maxDurationDays?: number;
  /** Lags longer than this many working days (10). */
  maxLagDays?: number;
  /** Total slack below this many working days is near-critical (2). */
  nearCriticalDays?: number;
  /** Tolerated slip of the project finish against the baseline (0). */
  projectSlipDays?: number;
  /** Tolerated slip of a milestone against the baseline (5). */
  milestoneSlipDays?: number;
  /** Tolerated difference between expected and reported % complete, in points (25). */
  progressTolerance?: number;
  /** More findings of one code than this are grouped into one (10); 0 never groups. */
  groupAbove?: number;
  /** Milestone classes that need a deadline (`["payment"]`). */
  deadlineClasses?: string[];
  /** Codes not to report. */
  ignore?: string[];
  /** Only these categories. */
  only?: ReviewCategory[];
  /** Minimum severity. */
  min?: ReviewSeverity;
}

export interface ReviewFinding {
  code: string;
  severity: ReviewSeverity;
  category: ReviewCategory;
  /** The task or milestone; `null` for project-level, resource-level and grouped findings. */
  item: string | null;
  /** All affected items (grouped findings, duplicate names, overallocated resources). */
  items?: string[];
  /** Short name of the rule. */
  title: string;
  message: string;
  hint: string | null;
  /** The numbers behind the finding (days, slack, percentages, dates); grouped: `{count, details}`. */
  data: Record<string, unknown>;
}

export type ReviewResult =
  | {
      ok: true;
      findings: ReviewFinding[];
      summary: { errors: number; warnings: number; infos: number; total: number; byCategory: Record<ReviewCategory, number> };
      options: Required<ReviewOptions>;
    }
  | Failure;

export type EditResult =
  | { ok: true; ops: Operation[]; document?: HitosDocument; diagnostics?: Diagnostic[]; id?: string; value?: unknown; [extra: string]: unknown }
  | Failure;

export type EditAction =
  | "predecessors" | "resources" | "duration" | "indent" | "outdent" | "progress" | "update_through"
  | "set_start" | "set_finish" | "remaining" | "constraint" | "link" | "parse_date"
  | "next_id" | "add_item" | "new_calendar" | "calendar_week" | "exception" | "remove_exception"
  | "import_ics" | "absence" | "availability" | "chain" | "unlink";

/**
 * Language of the human-readable texts in responses: `"en"`, `"es"`, `"de"`, or a tag such as
 * `"en-US"` (English with month-first dates when parsing `03/10/2027`), `"de-DE"`, `"es-419"`.
 */
export type Lang = "en" | "es" | "de" | (string & {});

export type Request =
  | { fn: "schedule"; document: HitosDocument; lang?: Lang }
  | { fn: "apply"; document: HitosDocument; ops: Operation[]; lang?: Lang }
  | { fn: "edit"; action: EditAction; document: HitosDocument; apply?: boolean; lang?: Lang; [arg: string]: unknown }
  | { fn: "review"; document: HitosDocument; options?: ReviewOptions; lang?: Lang }
  | { fn: "share"; document: HitosDocument; without?: string[]; lang?: Lang }
  | { fn: "share_categories"; lang?: Lang };

export type WasmSource = string | URL | ArrayBuffer | ArrayBufferView | Response | WebAssembly.Module;

export interface LoadOptions {
  /** Language of diagnostic messages, notes, reports and default names. Default `"en"`. */
  lang?: Lang;
}

export declare class Hitos {
  private constructor(exports: WebAssembly.Exports, options?: LoadOptions);
  /** Language sent with every request that has no `lang` of its own. Can be changed at any time. */
  lang: Lang;
  /** Loads the engine; without a source, the `hitos.wasm` shipped with the package. */
  static load(source?: WasmSource, options?: LoadOptions): Promise<Hitos>;
  /** Raw JSON-in, JSON-out call. */
  callText(text: string): string;
  call(req: Request): ScheduleResult | EditResult | ReviewResult;
  schedule(doc: HitosDocument | string): ScheduleResult;
  validate(doc: HitosDocument | string): { ok: boolean; diagnostics: Diagnostic[] };
  /** Plan review: exact checks with codes, messages, hints and numbers. */
  review(doc: HitosDocument | string, options?: ReviewOptions): ReviewResult;
  apply(doc: HitosDocument | string, ops: Operation[]): ScheduleResult;
  edit(doc: HitosDocument | string, action: EditAction, args?: Record<string, unknown>): EditResult;
}

export declare function load(source?: WasmSource, options?: LoadOptions): Promise<Hitos>;
export default Hitos;
