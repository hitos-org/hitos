# Changelog

What changes in each version of Hitos. Newest first. Changes that are done but not yet in a published
version go under **Unreleased**; when a version is built, that section gets its number and date.

Each entry says what a user notices, and whether plans saved with an earlier version are affected.

## Unreleased

- The browser viewer (also the online demo at hitos.org/demo) opens **Microsoft Project XML** files: drag the
  `.xml` onto the page or use **Open file**. The plan is converted and calculated in the browser, opens with
  unsaved changes, and a note lists what did not carry over exactly. Save it with **Save .hitos**. Plans saved
  with earlier versions are not affected.

## 0.1.3 — 2026-11-27

### Weekly view
- New **Weekly** view next to Gantt: this week's and the next weeks' tasks, by week, by responsible or by resource,
  with who does each task (the assigned resources) and who is responsible for it, a status (done, in progress, not started, waiting, late, blocked), the progress bar, the finish
  and one line saying what matters (why it is late, what it waits for, why it is blocked). Hitos calculates the
  status from dates, progress, links, the baseline and deadlines; "late" uses the same rules as the plan review.
- **Responsible** for a task or a whole phase (its tasks inherit it, shown as "Ana (phase)"), in the task
  information. It is who follows the task up, not who does it: it adds no hours or costs. Also as an optional
  **Responsible** column in the Gantt.
- **Blocked**, with a reason, in the task information: for a problem the plan cannot show. It never moves dates.
- **Email draft** per person, for each responsible person (with who does each task) or each resource: one email with all their tasks, which opens in Outlook or another mail program as a
  draft to review and send. Nothing is sent automatically.
- In the terminal: `hitos week` (also `--eml <folder>` for everyone's drafts, `--for resource` for the resources').
- The task details panel on the right is no taller than the plan and scrolls by itself, so Other projects,
  Resources and Calendars stay right below the plan. Its sections fold: Update task and Publish start closed,
  and each one stays as you leave it.

### Other changes
- `hitos schedule --progress override` and `--critical-slack P2D` (scheduling options that only existed inside
  the engine). They are recorded in the plan's calculated data; the browser editor recalculates such a plan
  with the normal options.
- Exporting to MS Project reports "responsible" and "blocked" as not carried over (MS Project has no such fields).
- "Share…" without notes keeps a task blocked but removes the reason; with anonymized resources, the
  responsible is renamed too.
- Converting `.mpp` files: messages from the converter now come in English, Spanish or German.
- The list of third-party licenses includes the full license of the `cel` library.
- Wherever costs are shown (Costs view, status report, task information, the cost figure at the top, `hitos costs`), a note says they are estimates calculated from the data entered and that actual costs may differ.
- Contact address for questions and licenses is now info@hitos.org (license, notices, installer, README).
- The installer shows the terms of use in the chosen language (English, Spanish or German) and they must be accepted to install: Hitos is used at your own risk, without warranty, with liability limited as far as the law allows.

### Plans saved with earlier versions
- Not affected: they open and calculate as before. Plans that use "responsible" or "blocked" open in older
  versions too, which keep both fields but do not show them.
- Because the version number changed, each plan is recalculated once when it is opened; dates and costs stay
  the same.

## 0.1.2 — 2026-11-25

- Resource rates have clear names in English and German: "Rate per hour" and "Cost per use" instead of
  the MS Project terms "Std. Rate" and "Cost/Use" ("Stundensatz", "Kosten pro Einsatz"). Rate fields show
  the project currency, and hovering over them explains what to enter, with an example.
- This list of changes (`CHANGELOG.md`) is now installed next to the user guides.

### Plans saved with 0.1.1 or earlier
- Not affected: they open and calculate exactly as before. Because the version number changed, each plan is
  recalculated once when it is opened; dates and costs stay the same.

## 0.1.1 — 2026-11-24

### Costs
- **Cost = spent + remaining.** A recorded actual cost above the estimate now shows in the task, its
  phase, the project and the variance against the baseline. Before, the cost kept the estimate and the
  remaining cost could be negative.
- **Cost by period and S curve.** New **Costs** view next to Gantt and Resource usage: what falls in each
  day, week or month per person and fixed costs, with the forecast, the baseline and what has been spent.
  Also in the status report and in the terminal (`hitos costs`).
- **Rate changes by date** are applied within a task: hours before the change pay the old rate.
- **When a cost counts** (at the start, spread over the work, at the end), per resource and for fixed costs.
- **Overtime** (hours paid at the overtime rate) and **actual work per person**, in a new **Costs** tab of the
  task information. The overtime rate and the accrual are set in the Resources panel.
- Project cost split into own resources, third parties and fixed costs.
- Fixed: a supervisor assigned to a phase now counts in that person's total cost.
- MS Project import and export carry actual work, overtime work and accrual.

### AI
- An AI connection is set up once per computer and is available in every plan.
- The API key is kept in the system's credential store (Windows Credential Manager, macOS keychain,
  Linux Secret Service), never in a file.
- The connection is checked before it is saved, with plain messages ("Ollama is not answering", "the key
  was rejected", "install the model with ollama pull …"). **Test connection** and **Disconnect** buttons.
- "OpenAI or compatible" works with an empty address (the official one is used).

### Updates
- The installer shows which version is installed and what is updated, asks before reinstalling the same
  version or going back to an older one, and closes Hitos if it is open.
- `hitos upgrade` brings this computer's settings up to date between versions (run by the installer).
- A plan in a newer format, or last calculated by a newer Hitos, shows a warning (`HIT-Q001`, banner in
  the browser). Another major format version is not calculated (`HIT-E002`).

### Plans saved with 0.1.0
- They open unchanged and are recalculated with 0.1.1 when opened. Dates do not change. Costs only change
  where an actual cost above the estimate was recorded, or where a rate changes in the middle of a task.
- Hitos 0.1.0 can still open plans saved with 0.1.1 and keeps their new data, but calculates costs the old way.

## 0.1.0 — 2026-11-23

First installable version.

- Windows installer without administrator rights, Start menu entry with the Hitos logo, `.hitos` files
  open in the browser editor. Runs without a console window and closes itself after 15 minutes unused.
- Start screen with new plan, my plans and import from MS Project.
- Scheduling engine (critical path, calendars, resources, costs, baselines, progress, earned value,
  resource leveling), browser editor, triggers, connectors, agents, MS Project import and export.
