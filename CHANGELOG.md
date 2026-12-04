# Changelog

What changes in each version of Hitos. Newest first. Changes that are done but not yet in a published
version go under **Unreleased**; when a version is built, that section gets its number and date.

Each entry says what a user notices, and whether plans saved with an earlier version are affected.

## Unreleased

## 0.2.0 — 2026-12-04

### Portfolio
- **New portfolio** on the start screen: tick several plans and see their status side by side, worst first. Each
  row has a traffic light (off track, at risk, on track, not available) with the reason in one line, the finish
  and slip against the baseline, progress, cost against the baseline, the next milestone, late tasks, dependencies
  on other plans at risk and when the plan was last updated. Below: a timeline of all plans and the list of
  dependencies at risk. **Open plan** opens it in the editor. The portfolio only reads the plans and refreshes
  every few seconds while it is open; keep plans and portfolio in a shared folder so everyone sees the latest.
- Thresholds of the traffic light in the portfolio file (`project.portfolio`: `redSlipDays`, `redCostPercent`,
  `staleDays`; defaults 10 working days, 10 % and 14 days).
  A baseline saved without costs gives "at risk" with a note that the cost overrun cannot be measured.
- **Trend** per plan: worse, better or no change since last week (its old colour, how far its finish moved and how
  much its cost changed). The portfolio keeps one snapshot per week in its own file (`history`).
- **All plans:** budget, expected cost and difference, when all plans use the same currency.
- **Milestones in the next 30 days** of all plans, with their slip, missed deadlines and who is responsible
  (`milestoneDays` changes the 30).
- **People overloaded across projects:** someone whose work in several plans adds up to more than their capacity,
  when and in which plans. The same person is recognised by e-mail, or else by name.
- **Combined Gantt** tab: all plans on one time scale with their phases or all their tasks, progress, critical
  tasks and baseline (read-only).
- Status icons with their own shape (check, warning triangle, stop sign, dash), not only a colour, so the status
  reads without telling colours apart. On the timeline and the Gantt, the delay against the baseline is striped
  and each plan shows its finish date and slip.
- **Manager's note** on each plan, kept in the portfolio file with its date, never in the plan.
- **Report (HTML)** that opens without Hitos, **e-mail draft** (`.eml`) with the summary and the report attached
  (nothing is sent), and **Print / PDF**.
- In the terminal: `hitos portfolio <portfolio.hitos>` (`--json`, `--html`, `--eml`) and `hitos portfolio new`.
- A portfolio is a program document (`subprojects`); programs made with `hitos program` open as a portfolio too.
  Plans saved with earlier versions are not affected.

### Settings and updates
- **Settings** (⚙) on the start screen and in the plan editor: shows the installed version and has **Check for
  updates**, which asks hitos.org whether there is a newer version and links to the download. Hitos only contacts
  hitos.org when you press the button; nothing about your plans is sent. In the terminal: `hitos check-updates`.

### Fixes
- `hitos start <folder>` with a relative folder could not open plans.
- Renaming a plan on the start screen now also updates the portfolios and plans in the same folder that point to
  it; before, they lost the plan and showed its old name as not available.

### Viewer
- The browser viewer (also the online demo at hitos.org/demo) opens **Microsoft Project XML** files: drag the
  `.xml` onto the page or use **Open file**. The plan is converted and calculated in the browser, opens with
  unsaved changes, and a note lists what did not carry over exactly. Save it with **Save .hitos**. Plans saved
  with earlier versions are not affected.

### Plans saved with earlier versions
- Not affected: they open and calculate as before. A portfolio file opens in older versions as a program.
- Because the version number changed, each plan is recalculated once when it is opened; dates and costs stay
  the same.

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
