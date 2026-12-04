# Hitos user guide

*English · [Español](guia-de-uso.md) · [Deutsch](benutzerhandbuch.md)*

Hitos takes a project from start to finish: create the plan, link tasks, assign resources and costs, save a baseline, update progress and react to delays. Every change is saved to the `.hitos` file and can be undone.

Requirements: the `hitos` program (build it with `cargo build --release`; it ends up in `target/release/hitos.exe`) and, for editing in the browser, `dist/hitos.wasm` (`bash scripts/build-wasm.sh`).

**Language.** The command-line options have English names, and the Spanish ones keep working (`--name` or `--nombre`, `--start` or `--inicio`, `--duration` or `--duracion`). Messages are shown in the language chosen with `--lang en|es|de`, the `HITOS_LANG` variable or, failing that, the system language. Running `hitos` with no arguments prints every command.

**No commands.** Double-click `hitos.exe` (or type `hitos start`): a page opens in the browser with **New plan** (name, start and working time), **My plans** and **Import from MS Project** (an XML file saved from MS Project). Plans are kept in `Documents\Hitos`, every change is saved automatically, and the plan's **My plans** button goes back to that page. To quit, close the black window. `hitos.wasm` must be next to `hitos.exe`.

## 1. Create a project

```
hitos new kitchen.hitos --name "Kitchen remodel" --start 2027-03-01 --currency EUR
hitos new plant.hitos --name "South plant" --start 2027-05-03 --from templates/plant.hitos
```

- `--calendar` accepts `lun-vie-8-17` (Monday to Friday, 8:00 to 17:00; the default), `lun-vie-7-16`, `lun-sab-8-17` and `24x7`. These are the IDs of the predefined calendars.
- `--from` copies a template and shifts its dates to the new start, without progress or baselines.

## 2. Tasks, milestones and summary tasks

```
hitos add kitchen.hitos summary "Works"
hitos add kitchen.hitos task "Demolition" --duration 2d --under F1
hitos add kitchen.hitos task "Plumbing" --duration 3d --under F1 --pred "T1"
hitos add kitchen.hitos milestone "Kitchen finished" --pred "T4" --class payment --deadline 2027-03-12
hitos set kitchen.hitos T2 --duration 4d --name "Plumbing and drains"
hitos indent kitchen.hitos T5        hitos outdent kitchen.hitos T5
hitos move kitchen.hitos T3 --after T1
hitos remove kitchen.hitos T6        hitos remove kitchen.hitos F2 --cascade
hitos show kitchen.hitos --level 2 --costs
```

- IDs are assigned automatically: `F1, F2…` for summary tasks (phases), `T1, T2…` for tasks and `M1…` for milestones. Use `--id` to choose one.
- Durations are written as in professional planners: `3d`, `3 days`, `4h`, `90m`, `2w`, `0.5d`.
- Indenting a task under another turns the one above into a summary task, as in professional planners.
- `--duration +2d` or `-1d` adds to or subtracts from the current duration.
- The Spanish words also work: `tarea`, `hito` and `resumen`.

### Typing start and finish dates (as in professional planners)

```
hitos set kitchen.hitos T5 --start 2027-03-10         # won't start before 10 March ("Start No Earlier Than" constraint)
hitos set kitchen.hitos T5 --start -                  # removes the constraint: back to "As Soon As Possible"
hitos set kitchen.hitos T5 --finish 2027-03-12        # the duration becomes whatever fits up to 12 March
hitos set kitchen.hitos T5 --constraint "MSO 2027-03-10 14:00"
```

- **Dates:** `2027-03-10` is the safest form. Dates with slashes or dots are read **day first**: `10/03/2027`, `10/03/27` and `10.03.2027` are all 10 March. A time is optional (`2027-03-10 14:00`). Without a time, a start is the first working minute of that day and a finish the last one.
- **Typing a start** on a task that hasn't started sets "Start No Earlier Than" (SNET) on that date, just like professional planners; the task moves, and its successors with it. If the task has already started, its actual start changes. If it had another constraint (MSO, for example), that constraint is replaced and you are told.
- **Project start:** to move the whole plan (for example, because the contract signature is delayed), change the "Project start" field in the viewer toolbar, or `project.start` in the file. Everything without predecessors or a constraint starts there and the rest moves with it, without adding constraints to the tasks.
- **Typing a finish** on a task that hasn't started changes its duration; on a started task it changes the remaining duration (counted from where work resumes); on a finished task, its actual finish.
- **Constraints:** `SNET` Start No Earlier Than, `SNLT` Start No Later Than, `FNET` Finish No Earlier Than, `FNLT` Finish No Later Than, `MSO` Must Start On, `MFO` Must Finish On, `ALAP` As Late As Possible, `ASAP` As Soon As Possible. The Spanish MS Project names are also accepted (`no comenzar antes del 10/03/2027`). Predecessors still prevail over SNET: if a task cannot start on the date you typed, the viewer explains why.

## 3. Linking tasks (several predecessors)

The predecessors column uses MS Project syntax: the type (`FS`, `SS`, `FF`, `SF`) and the lag written right after the ID, separated by `;`.

```
hitos set kitchen.hitos T4 --pred "T2; T3FF+1d; T1SS+50%"
hitos link kitchen.hitos T1 T4 --type SS --lag 2d
hitos unlink kitchen.hitos T1 T4
```

- Without a type, the link is `FS` (finish-to-start). A number is a **row number** (`5` is the fifth row, in outline order: each summary task followed by what it contains), the same one the viewer's "#" column shows; IDs (`T5`) are written as they are. The link is always stored by ID, so inserting or moving rows doesn't change it: only the numbers you see change. `hitos link` also accepts row numbers.
- **Lag and lead:** `T1FS+2d` starts 2 working days after T1 finishes; `T3SS-1d` starts one day *before* T3 starts (a negative lag is a lead); `T4FF+50%` finishes when T4 does plus half its duration. Lag is written in days (`d`), hours (`h`), weeks (`w`) or `%` of the predecessor.
- **Each link has its own lag.** With several predecessors (`T3FS+1d; T4FS+2d`), the task starts when the most demanding one allows; changing the lag of one only affects that link. `hitos link` on an existing link changes its type or lag.
- A link to or from a **summary task** applies to all of its tasks: links into it make all of them wait; links out of it make the successor wait for the last one.

## 4. Resources, assignments and costs

```
hitos resource add kitchen.hitos ana --name "Ana Lopez" --rate 35 --email ana@company.com
hitos resource add kitchen.hitos plumbing --name "Ruiz Plumbing Ltd" --external --rate 45 --per-use 60
hitos resource add kitchen.hitos tile --name "Tile" --type material --unit m2 --per-unit 28
hitos set kitchen.hitos T2 --resources "plumbing; ana[50%]"
hitos assign kitchen.hitos T4 tile --quantity 18
hitos set kitchen.hitos T4 --fixed-cost 250
hitos resource list kitchen.hitos
```

| Type | What it is | Cost |
| --- | --- | --- |
| `work` (default) | People or equipment, internal or `--external` | Hours × rate + cost per use |
| `material` | Consumed by quantity | Quantity × price per unit |
| `cost` | An amount per assignment (travel, a licence) | The amount (`--amount`) |

- **Work** is duration × units. A task's cost adds up its assignments and its fixed cost; summary tasks and the project add up their tasks.
- **Cost = spent + remaining.** What is spent comes from progress (estimate × % complete), from the hours each person really worked, or from the actual cost you record. What remains is the planned work still to do. So if a task has already spent more than planned, its cost, its phase and the project show it.
- **Rate changes by date:** if a rate goes up in the middle of a task, the hours before the change pay the old rate and the rest the new one.
- **Resource calendars:** a resource with its own calendar makes the task work only when both the task and the resource are working, as in professional planners.
- **Overallocation:** Hitos warns (HIT-Q040) when a resource goes over its capacity on a day, with the peak as a percentage. It does not level resources automatically.

### Costs: what is spent, what remains and when

> Costs are estimates: Hitos calculates them from the rates, amounts and progress you enter. Actual costs may differ, so check them against your invoices and accounts.

- **Task information → Costs** (double-click the row number): fixed cost and **when it counts** (at the start, spread over the work, at the end), the **actual cost** (leave it empty to take it from progress) and, per person, **overtime** and **actual work** in hours.
- **Actual work per person:** when someone records the hours they really worked, their cost is those hours plus the planned work still to do. The others keep following progress.
- **Overtime:** hours of the work paid at the person's **overtime rate** (Resources panel). They change neither dates nor total work.
- **When the cost counts** (resource or fixed cost): it does not change how much something costs, only in which month it falls. A supplier paid on delivery is "at the end"; a deposit, "at the start".
- **Costs view** (button next to **Gantt** and **Resource usage**): what falls in each day, week or month per person and fixed costs, with the **S curve**: forecast (spent + remaining), baseline (dashed) and what has been spent up to the status date. Also own resources, third parties and fixed costs separately. In the terminal: `hitos costs plan.hitos --step month` (`--json`, `--csv`).
- The **status report** includes the S curve and the split by origin.
- **Plans saved with an earlier version** open as they are. Hitos recalculates them: dates do not change; costs only change where an actual cost above the estimate was recorded (now the cost shows it) or where a rate changes in the middle of a task.

Changing a resource, its absences and its availability:

```
hitos resource set kitchen.hitos ana --capacity 50% --rate 38 --calendar late-shift
hitos resource absence kitchen.hitos ana --from 2027-08-02 --to 2027-08-13 --name Holidays
hitos resource absence kitchen.hitos ana --from 2027-03-05 --hours 08:00-12:00 --name "Doctor"
hitos resource availability kitchen.hitos ana --to 2027-03-14 --capacity 0
hitos resource availability kitchen.hitos ana --from 2027-03-15 --to 2027-04-30 --capacity 50%
hitos resource availability kitchen.hitos ana --clear
```

- **Absences** (holidays, sick leave, a day off) are exceptions in the person's calendar and **do move the dates** of their tasks. If the person has no calendar of their own, Hitos creates `res-ana`, based on theirs or on the project's, and assigns it. `--hours` gives the hours they do work that day.
- **Capacity** (`--capacity`): how much of their working day the person gives to the plan (100% = full time). **Availability**: capacity by period (`--from`/`--to`, each optional); on a given day the last period that covers it applies and, if none does, the general capacity. It only counts for overallocation: it doesn't move dates.
- `hitos resource list` shows each resource's calendar and capacity (`+2p`: two availability periods).
- **Level resources** (like "Level All" in MS Project): `hitos level plan.hitos`, or the **Level resources** button in the viewer's Resources panel. It delays unstarted tasks so that nobody is overallocated: of the tasks that overlap, the one that starts later (or, if equal, the one with more slack) waits until the other finishes. The delay is stored on the task (`levelingDelay`, "Leveling delay" column) and "Why this date" explains it. It is measured in elapsed days, as in professional planners ("3 edays"), and goes unchanged to and from MSPDI. It does not move started tasks or tasks with MSO/MFO; if something cannot be resolved, it says so. **Clear leveling** (or `hitos level plan.hitos --clear`) removes every delay. It can be undone.
- The Spanish subcommands `ausencia` and `disponible` also work.

### Choosing resources and seeing their usage (in the browser)

- **Resource picker.** Double-click (or Enter) on the Resources column, or the **Resources…** toolbar button, opens the picker. Filter by name, **group or department** (the resource's `group` field: "Electrical", "Civil"…), internal or external, type and **"Only available in these dates"**. Next to each person you see how busy they are in the task's dates outside it (red if already full). Tick whoever you need and type their % ("20" = 20 % of their working day). You can also create a new resource from there. Typing in the cell (`pedro[20%]; ana`) still works.
- **Several rows at once.** With several rows selected (Ctrl or Shift + click), the picker assigns to all of them. Someone on only some of them shows half-ticked and is left alone unless you touch it.
- **A supervisor on a phase.** Assign them to the phase (the summary), for example `marta[20%]`: they work that 20 % over the whole span of the phase, which follows the phase if it moves. You can also assign them to individual tasks; the loads add up. Their cost counts in the phase and their progress is the phase's.
- **Resource usage.** The **Resource usage** button, next to **Gantt**, shows each person by day, week or month in % of a full working day, in red where some day goes over their capacity. ▸ expands their tasks; clicking a cell shows which tasks fill it, with **Show in Gantt** and **Level resources**. Filter by group, internal or external and "Only overallocated".
- **Gantt filter by resource.** The Gantt's **Resource** drop-down shows only that person's tasks and phases.
- Set the group in the Resources panel ("Group / department") or with `hitos resource set plan.hitos pedro --group Electrical`.

## 5. Calendars and holidays

A calendar says which days and hours are worked. The project calendar applies to every task; a task or a resource can have its own.

```
hitos calendar list kitchen.hitos
hitos calendar show kitchen.hitos lun-vie-8-17          # resolved week, hours per day and week, exceptions
hitos calendar set kitchen.hitos lun-vie-8-17 --days mon-fri --hours 08:00-12:00,13:00-17:00
hitos calendar set kitchen.hitos lun-vie-8-17 --day fri --hours 08:00-14:00 --day sat --nonworking
hitos calendar set kitchen.hitos lun-vie-8-17 --day fri --hours -      # Friday goes back to the general hours
hitos calendar set kitchen.hitos lun-vie-8-17 --hours-per-day 8
```

- **Hours per weekday:** `--days` sets the working days and `--hours` the general working hours; `--day X --hours ..` gives one day its own hours and `--day X --nonworking` makes it a day off. Days are written `mon-fri`, `mon,wed,fri` or `1,2,3` (1 = Monday); Spanish abbreviations (`lun-vie`) also work.
- **Hours per day** (`--hours-per-day`, as in professional planners): how many hours "1d" is when you type durations. By default, the longest working day of the week.

**Base calendars.** A calendar can be based on another: it takes its week and its holidays and adds its own (where they overlap on a day, its own wins). That way a holiday added to the project calendar reaches every personal calendar based on it.

```
hitos calendar new kitchen.hitos late-shift --name "Late shift" --base lun-vie-8-17
hitos calendar set kitchen.hitos late-shift --hours 14:00-22:00
hitos calendar new kitchen.hitos workshop --preset lun-sab-8-17     # predefined: lun-vie-8-17, lun-vie-7-16, lun-sab-8-17, 24x7
hitos calendar default kitchen.hitos workshop                       # becomes the project calendar
hitos calendar remove kitchen.hitos workshop                        # only if nothing uses it
```

**Holidays and exceptions:**

```
hitos calendar exception kitchen.hitos lun-vie-8-17 --date 2027-03-19 --name "Bank holiday"
hitos calendar exception kitchen.hitos lun-vie-8-17 --date 2027-08-02 --to 2027-08-13 --name "Summer shutdown"
hitos calendar exception kitchen.hitos lun-vie-8-17 --date 2027-12-24 --hours 08:00-12:00 --yearly --name "Christmas Eve"
hitos calendar exception kitchen.hitos lun-vie-8-17 --date 2027-04-10 --hours 08:00-13:00 --name "Make-up Saturday"
hitos calendar import-ics kitchen.hitos lun-vie-8-17 holidays-2027.ics
hitos calendar remove-exception kitchen.hitos lun-vie-8-17 --date 2027-03-19      # or --name "Bank holiday"
```

Without `--hours`, the day (or range) is nonworking; with `--hours`, only those hours are worked, even on a day that is normally off. `--yearly` repeats it every year. Repeating a date replaces the earlier exception; importing the same `.ics` twice doesn't duplicate holidays.

Personal calendars and absences are covered in section 4.

## 6. Baseline

```
hitos baseline kitchen.hitos --name "Accepted budget"                   # BL0, and it becomes the active one
hitos baseline kitchen.hitos --id BL1 --name "April replan"
hitos baseline kitchen.hitos --active BL1
hitos baseline kitchen.hitos --id BL0 --only T7,T8                      # adds new tasks without touching the rest
hitos baseline kitchen.hitos --compare BL0 BL1
```

With an active baseline, `show` and the viewer display the date variance (in working days) and the cost variance.

In the viewer, the **Baselines** panel (below Calendars) does the same without the terminal: save a new one or overwrite an existing one (it asks for confirmation and can be undone), save only the selected tasks, and choose which one the plan is compared with. To keep the comparison with the contract, save each replan as a new baseline and leave the original alone.

## 7. Updating progress

```
hitos progress kitchen.hitos --status-date 2027-03-08 --up-to-date   # everything scheduled up to that date is taken as done
hitos progress kitchen.hitos T2 --pct 40 --remaining 3d              # 40% done, and 3 days remain rather than the planned ones
hitos progress kitchen.hitos T3 --finish 2027-03-05                  # finished
hitos progress kitchen.hitos T5 --start 2027-03-09
```

- `--up-to-date` is MS Project's "Update Project". Afterwards, correct only the tasks that didn't go as planned.
- **Remaining work** never starts before the status date.

### "We're late: we need 2 more days"

The usual case halfway through a task: it is 50% complete, the status date is today and it's clear that it needs at least two days more than planned.

```
hitos progress kitchen.hitos T2 --pct 50                 # what is done
hitos progress kitchen.hitos T2 --remaining +2d          # what remains: two days more than was left
hitos set kitchen.hitos T2 --finish 2027-03-15           # or directly: it will finish on 15 March
```

- `--remaining` takes a value (`3d`, what remains from now on) or a change (`+2d`, `-1d`). The finish moves, and the successors with it; the engine counts the remaining duration from where work resumes (the end of the completed part or, if later, the status date).
- If the percentage goes up later, the extra work done is taken off what remained: the total work doesn't change, as in professional planners.
- `--start -` clears the actual start (the task goes back to "not started") and `--finish -` clears the actual finish (it reopens).

### Earned value

With a **status date** and a **baseline with costs**, Hitos computes earned value with the standard method:

- **PV (planned value):** what the baseline expected to spend up to the status date.
- **EV (earned value):** the baseline cost times % complete.
- **AC (actual cost):** what has been spent.
- **SPI** = EV / PV (below 1: behind schedule) and **CPI** = EV / AC (below 1: spending more than planned).
- **EAC:** what it will cost at the end if cost performance stays the same; **VAC:** the difference from the budget.

`hitos show` sums it up in one line; the viewer shows the **Earned value** card and, under Columns, "Planned value", "Earned value", SPI, CPI and EAC per task and per phase.

### Weekly view: who has what this week

The **Weekly** button, next to **Gantt**, lists the tasks of this week and the next ones, like a team board. Each row shows who does it and who is responsible, a coloured status, the progress and the finish date, and one line saying what matters ("Should have finished Wed 25/11", "Waits for: Permit", the reason it is blocked).

- **Status**, calculated by Hitos, nobody has to maintain it: *Done*, *In progress*, *Not started*, *Waiting* (a task it depends on is not finished), *Late* (it should have started or finished by now, is behind on its % complete, finishes after its baseline or its deadline) and *Blocked*.
- **Blocked** is the only one you set yourself, for a problem the plan cannot see (a missing permit, waiting for the client): in the task information, tick **Blocked** and write the reason. It does not move dates.
- **Does it** and **Responsible** are two different questions. *Does it* are the resources assigned to the task (Resource Names in the Gantt): their hours and costs count. *Responsible* is who answers for it and follows it up, chosen in the task information for a task or for a whole phase; the phase's tasks inherit it, shown as "Ana (phase)". A phase lead does not need to be assigned to any task, so it adds no hours. The Gantt can show it too: **View → Columns → Responsible**.
- "This week" is the week of the status date; without one, today's. **By week**, **By responsible** (what each lead follows up, with who does each task) or **By resource** (each person's work); how many weeks, one person only, hide finished.
- **Email draft** (with **By responsible** or **By resource**): downloads one email per person with all their tasks (for a lead, with who does each one), grouped as late, blocked, in progress, starting this week, coming up and finished. Double-click it: it opens in Outlook (or your mail program) as a draft, addressed to the person's email, ready to review and send. Nothing is sent automatically, and each person gets one email, never one per task.
- In the terminal: `hitos week plan.hitos [--person ana] [--weeks 3]`, and `--eml folder` writes the drafts of every responsible person (`--for resource`: of every resource).

## 8. Triggers: reacting to what happens

```
hitos trigger recipes
hitos trigger add kitchen.hitos --recipe hito-se-mueve --days 1 --class payment --notify mail --to client@example.com
hitos trigger add kitchen.hitos --recipe fin-se-atrasa --days 5 --agent planner
hitos trigger add kitchen.hitos --recipe tarea-terminada --task M1 --api erp-invoices
hitos trigger activate kitchen.hitos TR-1
hitos run kitchen.hitos                 # one pass: detects changes, runs what is active, holds high-risk actions for approval
hitos runs kitchen.hitos                hitos approve kitchen.hitos <run>
```

- **Recipes** create a trigger without writing CEL. `hitos trigger recipes` lists them: `hito-se-mueve` (a milestone moves more than N days), `fin-se-atrasa` (the project finish slips N days or more), `tarea-terminada` (a task or milestone is finished), `fecha-limite` (a deadline becomes at risk), `debia-empezar` (a task should have started by the new status date and hasn't), `entra-en-ruta-critica` (a task enters the critical path).
- **Every trigger starts inactive.** A new or modified trigger does nothing until someone reviews and activates it.
- **Aliases** (`mail`, `planner`, `erp-invoices`) are configured in `.hitos-runtime/<project>/connectors.json`, outside the plan.
- **High-risk actions** (agent, local program) always wait for approval.

## 9. Undo, history and simulation

```
hitos history kitchen.hitos
hitos undo kitchen.hitos        hitos redo kitchen.hitos
hitos set kitchen.hitos T4 --duration 6d --dry-run       # shows the effect without saving
hitos apply kitchen.hitos changes.json                   # a hand-written transaction
```

- History is kept in `.hitos-history/` next to the plan. It keeps the last 200 changes and 30 daily copies. To change that on your computer, write `{"history": {"entries": 500, "backups": 90}}` in `settings.json` in your config folder (`%APPDATA%\hitos`, `$XDG_CONFIG_HOME/hitos` or `~/.config/hitos`), or set `HITOS_HISTORY_ENTRIES` and `HITOS_HISTORY_BACKUPS`, which take precedence. `0` means unlimited.
- If the file was changed outside Hitos, `undo` refuses unless you add `--force`.

## 10. Working in the browser

```
hitos serve kitchen.hitos --open
hitos serve kitchen.hitos --open --triggers     # the runtime also reacts to each change
```

- **Saving:** the viewer opens at `http://127.0.0.1:7311`, and each edit is saved to the file and to the history. Undo and redo in the viewer use that same history.
- **Security:** it only listens on your computer, and each session uses a random token.
- **Without a server:** `hitos export-html kitchen.hitos -o kitchen.html --wasm dist/hitos.wasm` writes a self-contained file that can also edit and save a copy.
- **Language:** the viewer has a language selector (English, Español, Deutsch).

**Editing as in a professional planner.** Double-click, Enter or F2 on a cell edits it (or just start typing over it); Tab moves to the next cell and Enter confirms and moves down to the next row.

- **Row number ("#"):** the first column numbers the rows in outline order, like the ID in MS Project. It is the number you type in the predecessors. When rows are inserted or moved the numbers change, but the links don't: they are stored by each task's permanent ID (`T5`), shown in the right-hand panel next to "Row n".
- **Typing tasks one after another:** the last row of the table, "Type a new task…", creates a task when you type its name. Enter creates it and gets the next one ready; Tab creates it and moves to its duration (afterwards, Enter goes back to the new row). In an empty plan it is the first row. New tasks last 1 d, start as soon as possible and are not linked automatically.
- **Inserting anywhere:** when you hover over a row, a "+" appears on its left that inserts a task **below** it, at the same level (in an expanded summary task, as its first task). The **Insert** key inserts one **above** the selected row, as in professional planners. The new task is ready for you to type its name.
- **Pasting from Excel:** with a name cell selected (or while typing in the new row), pasting several lines creates one task per line below that row. If the pasted text has a second column, it is the duration (`Facade⇥4d`).
- **Picking predecessors by clicking:** while editing the predecessors cell (or with the "+" that appears in it), click any other row or its bar: its number is added (FS). A notice at the top reminds you; Enter applies and Esc cancels. In the right-hand panel, "Pick in table" does the same but links on every click, until you press Esc. The panel's predecessor table shows each one as `#3 Name`, and its "Add" row accepts a row number.
- **Linking several:** select rows with Ctrl+click (individually) or Shift+click (a range) and press **Link** (Ctrl+F2): they are chained finish-to-start in row order. **Unlink** (Ctrl+Shift+F2) removes the links between the selected rows; with a single row, all of its links. If you select a summary task and its tasks, the summary task is skipped.
- **Linking by dragging:** when you hover over a bar, a small circle appears just before its start and another just after its end, outside the bar so that even a short bar has both. Drag one to another row: where you drop decides the other end. Left of the middle of that row's bar links to its start, right of it to its finish; the whole row counts, not just the bar, so short bars are easy to hit. From the finish circle to the left half gives finish-to-start (FS), to the right half FF; from the start circle, SS or SF. While you drag you see the line, a dot on the end it will join and the type of link. Esc cancels. Dragging the bar itself still moves it, and its right edge still changes the finish.
- **Splitting table and Gantt:** the vertical line between the table and the chart can be dragged (or moved with the arrow keys once focused). With a narrower table, "#" and the name stay fixed and the other columns scroll with the bar that appears below (or Shift + mouse wheel); wider than the table, it widens the name column. The browser remembers the width; double-click resets it.

| Key | What it does |
| --- | --- |
| Enter, F2, double-click | Edit the cell (typing over it also edits it) |
| Enter (while editing) | Confirm and move down to the next row; on the last one, opens the new row |
| Tab / Shift+Tab (while editing) | Confirm and move to the next / previous cell |
| Esc | Cancel the edit, pick mode or a drag |
| Arrow keys | Move around the table; Shift+↑/↓ extends the row selection |
| Tab / Shift+Tab on a name | Indent / outdent (also Alt+Shift+→/←) |
| Insert | Insert a task above the selected row |
| Delete | Delete the selected row |
| Ctrl+F2 / Ctrl+Shift+F2 | Link / unlink the selected rows |
| Ctrl+click, Shift+click | Select several rows |
| Ctrl+Z / Ctrl+Y | Undo / redo |

- **Columns:** Start and Finish are shown by default and can be typed in (start → "Start No Earlier Than"; finish → duration, or the remaining duration once started). Under "Columns" you can add Remaining (accepts `+2d`), Actual Start, Actual Finish and Constraint (`SNET 2027-03-10`, `ALAP`; empty = As Soon As Possible). A task with a constraint shows a small calendar icon next to its name; hover over it to see which one.
- **Dragging bars:** moving a bar sets its start (SNET on that date, in whole days); dragging its right edge changes the finish (the duration, or the remaining duration once started). Milestones can be dragged too. While you drag you see the new date; Escape cancels. A finished task can't be dragged, and a started one can only be stretched. It works with a mouse and with a finger; with the keyboard, the cells do the same.
- **Moving rows by dragging:** grab the row number (a dotted handle appears on its left when you hover) and drag it. Drop **between two rows** and it goes there, at the level of the row above (or as the first row of an open summary); a line marks the spot. Drop **on a row** and it goes inside it, at the end; if it was a task, it becomes a summary, as with indenting. A summary moves with everything it contains. Links do not change: only row numbers do. With several rows selected (Ctrl or Shift + click), drag any of them and they all move, together and in order. Esc cancels. Only in the "All" view and with a mouse.
- **Print or save as PDF:** the **Print** button (or Ctrl+P) prints the plan as you see it (collapsed rows, filters and columns) in landscape, with the Gantt fitted to the page width, the status date line and the baseline. For a PDF, choose "Save as PDF" in the browser dialog.
- **Update task** (right-hand panel, when a task is selected): % complete, actual start, remaining duration and actual finish, like the MS Project dialog. The "+1 d" and "+2 d" buttons add days to the remaining duration: the quick way to say "we're late". Below it, the constraint.
- **Successors column:** as in professional planners, with the same syntax as predecessors (`5; 7SS+1d`). Writing it replaces all the successors of that row. Add it with "Columns" if you don't see it.
- **Linking summaries:** summary rows also take predecessors and successors (cell, panel or dragging). A link to a summary makes every task inside it wait; each task still keeps its own links, and the later date wins (spec §7.5). A summary can't be linked to a task it contains.
- **Predecessors and successors:** the panel shows one table per side, one row per link, with its type and lag (`2d`, `-1d` for a lead, `4h`, `50%`) and a button to remove it; the last row adds one. From a task you can also edit the links to its successors. The predecessors column (`1FS+2d; 3SS-1d`, by row number) is still the quick way; hovering over the cell shows the names. Hovering over a bar shows its predecessors with their lags.
- **Each change** is saved in the history with a label, and Undo reverts it.

### More browser tools

- **Copy, cut and paste rows** (Ctrl+C/X/V), with their hierarchy, links and resources, also into another plan. **Fill down** (Ctrl+D) and **Ctrl+Enter** to apply what you type to all selected rows.
- **Find** (Ctrl+F) by name, ID, row number or notes. **Right-click** (or Shift+F10) on a row: insert, copy, cut, paste, indent, link, resources, information, notes.
- **Sort** by clicking a column header (within each phase) and **filter** with the "Filter…" box, in one column or all of them.
- **Notes** in the right-hand panel, with an icon on the row. New columns: WBS, total slack, baseline start and finish, variances and deadline (editable).
- **Task information** (Shift+F2 or double-click on "#"): General, Predecessors, Resources, Advanced (calendar, constraint) and Notes, and the **bar colour**.
- **Display** row: critical path on or off, progress line, timeline, split view (Gantt and usage of the selected row's resources) and which baseline is drawn. **Recurring task…** creates a phase with one task per occurrence.
- **Export**: MS Project (XML), the visible table as CSV and the `.hitos`. **Status report**: key figures, milestones, late tasks, critical path, overallocated resources and this week's changes, to print or save as PDF.
- **History**: every change with who and when; compare with or go back to a version (recorded as one more change), name it and use the daily copies.
- **Rules**: activate, pause and add triggers from recipes, approve runs and set up connectors (SMTP email, webhook) without storing passwords.
- **AI**: connect a model from any provider, ask with quick requests and accept or reject each proposal seeing its effect on the finish. Also `hitos ask plan.hitos "question"`.
- **Help** opens the quick guide; **F1**, the keyboard shortcuts.

## 11. Several projects

There are two ways to bring projects together:

**Insert** (copies and merges into a single plan):
```
hitos insert plant.hitos electrical-installation.hitos --under F3
```
Clashing IDs get a prefix (`other.T5`), links are remapped, identical calendars are reused and a resource with the same ID is the same resource.

**Program** (portfolio: each project stays in its own file and they are scheduled together):
```
hitos program new plants.hitos --name "Plants program 2027" --start 2027-03-01
hitos program add plants.hitos north-plant.hitos --id north
hitos program add plants.hitos south-plant.hitos --id south
hitos program link plants.hitos north:M3 south:E1 --type FS --lag 2d
hitos program schedule plants.hitos -o plants.combined.hitos
hitos program export-html plants.hitos -o plants.html --wasm dist/hitos.wasm
```
- **Start of each project:** each subproject respects its own start date.
- **Shared resources:** a resource with the same ID in two projects is the same person, and their overallocation is calculated across both.
- **Project not available:** if its file is missing, its last known dates are used and it is marked as out of date.
- **In the viewer,** each project is a level-1 row. With the level selector you can see the portfolio by phase (level 2) without the detail.

### Portfolio: the status of all your projects at a glance

A **portfolio** shows several plans side by side, worst first, so a manager sees at once what is going off track. It only reads the plans: nobody's plan is changed from it.

**Create it.** On the start screen, **New portfolio** → give it a name, tick the plans and **Create portfolio**. It is saved as a `.hitos` file next to your plans and appears in **My plans** with the label "Portfolio". With commands: `hitos portfolio new works.hitos --name "Works 2027" north.hitos south.hitos`.

**What you see**, one row per plan:
- A **traffic light** and the reason in one line: red (*off track*), amber (*at risk*), green (*on track*) or grey (*file not available*).
- **Finish** and **slip** against the baseline, **progress**, **cost** against the baseline, the **next milestone**, **late tasks**, **dependencies** on other plans at risk and when the plan was last **updated** (its status date).
- Click a row for all the reasons and the late tasks. **Open plan** opens it in the editor; its start-screen button brings you back to the portfolio.
- Below: a **timeline** with one bar per plan, its baseline finish and next milestone, and the list of **dependencies at risk**.

**The traffic light:**
- **Red:** finish 10 or more working days after the baseline, cost 10 % or more over the baseline, a deadline that will be missed, or a plan that cannot be calculated.
- **Amber:** any slip or extra cost, late tasks, a dependency on another plan at risk, no baseline, or a plan **not updated**: its status date is more than 14 days old, or it has none although it has started. A plan that looks on time but nobody updated is the risky case.
- **Green:** none of the above.
- You can change the thresholds in the portfolio file: `"project": {"portfolio": {"redSlipDays": 10, "redCostPercent": 10, "staleDays": 14}}`.

**Always up to date.** The portfolio stores where each plan is, not a copy. Each time it is opened, and every few seconds while it is open, it reads the plans as their owners last saved them. Keep the plans and the portfolio in a **shared folder** (a network drive, or a SharePoint, OneDrive or Teams library synced to the computer): paths are stored relative to the portfolio, so they work on every computer even if the drive letter differs. If a plan cannot be read, its last known dates are shown in grey.

**What else the portfolio shows:**
- **Trend:** for each plan, whether it is worse or better than last week (▲ worse, ▼ better, = no change): its old colour if it changed, how many working days its finish moved and how much its cost changed. The portfolio keeps one snapshot per week in its own file, so the trend appears from the second week on. The top shows how many plans got worse.
- **All plans:** the budget (the baseline costs), the expected cost and the difference, when all plans use the same currency.
- **Milestones in the next 30 days** of all plans, by date, with their slip against the baseline, whether they miss their deadline and who is responsible (the milestone's or its phase's *responsible*). Change the 30 days with `"milestoneDays"`.
- **People overloaded across projects:** someone who works in several plans may be fine in each one and still have more work than they can do when the plans are put together. The portfolio adds up each person's daily load from today on and lists who goes over their capacity, when and in which plans. The same person is recognised by e-mail, or else by name, so give people the same e-mail in every plan. It does not change the traffic lights.
- **Combined Gantt** (second tab): all plans on one time scale, worst first, with their phases or all their tasks (**Show**: plans, phases, all tasks; click a plan to open or close it). Bars show progress, critical tasks and the baseline. Read-only: dates are changed in the plan itself.
- **Manager's note** on each plan: click the row, write the agreed action or next step and **Save note**. It is saved in the portfolio file with its date, never in the plan, and appears under the plan's name.

**Send it.** **Report (HTML)** saves the portfolio as one file that opens in any browser without Hitos. **E-mail draft** saves an `.eml` with the summary as text and the report attached: it opens in Outlook or another mail program to add recipients and send; nothing is sent automatically. **Print / PDF** prints the page or saves it as PDF.

In the terminal: `hitos portfolio works.hitos` prints the same overview (`--json` for other programs, `--html report.html` for the report, `--eml draft.eml` for the e-mail draft).

### Seeing other projects inside yours (references)

Your plan depends on projects you do not control: a supplier's, engineering's, another site's. With a **reference** you see them inside yours, up to date and read-only, and link your tasks to what they deliver. Their file is never modified.

**1. The other project publishes its interface milestones.** Only what it publishes can be linked from outside; the rest is its own business:
```
hitos publish assembly.hitos M1                     (delivers: others may depend on it)
hitos publish assembly.hitos M2 --key fat            (with a chosen key)
hitos publish assembly.hitos T9 --needs              (needs something from outside)
```
The key (`panel-on-site`, `fat`) does not change when the task's number or name changes: the owner can reorganise their plan without breaking anyone.

**2. You add it as a reference and link to it.** In the viewer (`hitos serve`): **Other projects** button, top right → pick the plan from the list (it looks for `.hitos` files in your folder and the ones next to it) or type its path → **Add project**. To publish one of your tasks, select it: its panel has **Publish for other plans**. With commands:
```
hitos ref add site.hitos ../supplier/assembly.hitos        (short name: electrical-assembly)
hitos link site.hitos electrical-assembly#panel-on-site T2
```
- In the viewer, its items appear after yours, grey and with a padlock. You can also type their row number in the Predecessors column, or drag from their bar.
- When you link, your task is published automatically (as "needs" or "delivers"), so the other side sees that you depend on them.
- `hitos publish site.hitos --suggest` publishes at once all your tasks linked to other plans.

**See everything and link to any task.** By default you see the other plan in full, collapsed into one row (expand it with ▸). Its published milestones show their key (`#panel-on-site`): they are commitments and the best choice. You can also link to any other task of theirs (`electrical-assembly:T5`), with a warning (`HIT-M027`): it is internal planning and may change without them knowing you depend on it. Links between two tasks of the other plan are never created.

**If your task is the predecessor of one of theirs**, their task does not move: they get a **request**. When they open their plan they see "Site North asks that your Wiring start after its Build panel", with **See**, **Reject** and **Accept**. If they accept, their plan adds the reference to yours and the link by itself, and from then on their task follows yours. If they reject, nothing changes and they are not asked again. In your plan the link shows "awaiting answer", "accepted" or "rejected". If you remove an accepted link, they are notified and decide whether to remove theirs. With commands: `hitos requests assembly.hitos` and `hitos requests assembly.hitos accept 1`. The request is kept next to their plan in `assembly.hitos.requests`; their `.hitos` is never touched.

**3. What happens when dates change:**
- **Their delivery slips:** your task moves. With `hitos serve` open you see it within seconds ("References refreshed"); without it, with `hitos ref refresh site.hitos`. `hitos ref list site.hitos` tells you whether any changed since the last read.
- **Your delivery is late for what the other side needs:** their task does not move. You see warning `HIT-M023` ("T1 arrives 2 working days late for "panel" of "engineering"") and the negative slack.
- **They stop publishing a milestone you link to:** the link is not deleted; it is broken (`HIT-M024`) and keeps its last date.
- **Their file is missing** (another folder, another computer): the last copy saved in your plan is used, flagged as out of date.
- Other plans count neither for your finish nor for your critical path.

**What the other side sees of your plan:** everything except costs, resources, emails and notes. To show only your published milestones (for instance to a client), set `"share": "published"` in `project`. Costs, resources, emails and notes are never copied.

### Owner and editing in progress

```
hitos user "Ana Pérez"            (your name on this computer, once)
hitos owner assembly.hitos        (from now on the plan is yours)
```
- Whoever is not the owner opens it **read-only**, with a notice and two buttons: **Make my own copy** (another project, owned by them) or **Edit anyway** (recorded in the history).
- While someone edits it with `hitos serve`, there is an `assembly.hitos.lock` next to the file. Whoever opens it at the same time sees it read-only and gets the changes when the other person saves. If the program closed badly, the lock expires after 10 minutes.
- These are agreements between people, not permissions: whoever can write the file can change it. Real permissions will come with the server.

## 12. SQL queries

```
hitos query kitchen.hitos --tables
hitos query kitchen.hitos "SELECT i.name, c.finish, c.total_slack_days FROM items i JOIN computed c ON c.item_id = i.id WHERE c.critical ORDER BY c.start"
hitos query kitchen.hitos "SELECT * FROM downstream d JOIN items i ON i.id = d.descendant_id WHERE d.item_id = 'T2'" --csv
hitos query kitchen.hitos "SELECT * FROM events" --before kitchen-last-week.hitos
hitos query kitchen.hitos "SELECT * FROM impact ORDER BY finish_delta_days DESC" --impact T2=P5D
```
- **Read-only:** only read queries are allowed; the file is never modified.
- **Tables:** `project`, `items`, `computed`, `links`, `resources`, `assignments`, `critical_path`, `drivers`, `upstream`, `downstream`, `events` (with `--before`) and `impact` (with `--impact`). `total_slack_days` is the total slack in working days.
- **Output:** `--json` and `--csv` change the format.

## 13. Agents (any AI, agent framework or your own agent)

An agent **reads the plan and proposes changes**; it never writes to it. The engine recalculates every proposal and you decide.

### Connecting an AI (optional)

Hitos works fully without AI: the **Review** button, the Gantt, resources, costs, reports and imports never need one. The **AI** button opens the assistant; if nothing is connected yet, it shows a short form:

1. **Kind:** *Ollama (on this computer)*, *OpenAI or compatible* (also Mistral, Groq, OpenRouter, DeepSeek, LM Studio…) or *Anthropic*.
2. **Address:** leave it empty to use the provider's own; fill it in only for another compatible service or a server elsewhere.
3. **Model:** for Ollama, the list offers the models installed on this computer; for the others, the provider's model name.
4. **API key** (not for Ollama): the key from your account with the provider.
5. **Connect.** Hitos first checks that the service answers, that the key is accepted and that the model exists, and says plainly what is wrong if not (for example "Ollama is not answering" or "Install it with: ollama pull qwen3:8b").

- **Once per computer:** the connection is available in all your plans. It is kept in your settings folder (`%APPDATA%\hitos\connectors.json` on Windows, `~/.config/hitos/` elsewhere), never in a plan, so sharing a plan never shares it.
- **The key is never written to a file:** it goes to the system's credential store (Windows Credential Manager, the macOS keychain or the Secret Service on Linux, entry `Hitos/<name>`). If you prefer an environment variable, give its name under *Advanced*.
- **Ollama** is free and the plan never leaves your computer: install it from ollama.com, then for example `ollama pull qwen3:8b` in a terminal.
- **Test connection** and **Disconnect** appear next to each connected AI. Disconnecting also deletes its stored key.

```
hitos mcp kitchen.hitos                                  # MCP server over stdio for Claude Code, Claude Desktop or Hermes
hitos mcp kitchen.hitos --http 127.0.0.1:7400            # over HTTP, with a token
hitos trigger add kitchen.hitos --recipe fin-se-atrasa --days 3 --agent planner
hitos proposals list kitchen.hitos
hitos proposals show kitchen.hitos 1                     # changes, reasons and the real impact calculated by the engine
hitos proposals accept kitchen.hitos 1                   # applied like any other change: it can be undone
hitos proposals reject kitchen.hitos 1 --reason "There is no second crew"
```

Agents can also be configured by hand: for every plan in your settings folder (`connectors.json`, see above), or for one plan only in `.hitos-runtime/<project>/connectors.json`, which wins when both use the same name. A key is named with `tokenEnv` (an environment variable) or `credential` (an entry in the system's credential store):

```json
{
  "local":     {"type": "llm", "api": "ollama", "model": "qwen3:8b", "timeoutSeconds": 900},
  "openai":    {"type": "llm", "url": "https://api.openai.com/v1", "model": "gpt-5-mini", "tokenEnv": "OPENAI_API_KEY"},
  "anthropic": {"type": "llm", "api": "anthropic", "model": "claude-sonnet-5-5", "tokenEnv": "ANTHROPIC_API_KEY"},
  "planner":   {"type": "claude", "command": "claude", "mcp": true, "timeoutSeconds": 600},
  "hermes":    {"type": "hermes", "command": "hermes", "timeoutSeconds": 600},
  "openclaw":  {"type": "openclaw", "url": "http://127.0.0.1:18789", "agentId": "planner", "tokenEnv": "OPENCLAW_HOOKS_TOKEN"},
  "my-agent":  {"type": "agent-cli", "command": "python", "args": ["C:/agents/planner.py"]},
  "remote":    {"type": "agent-http", "url": "https://agents.example.com/plan", "tokenEnv": "AGENT_TOKEN"},
  "erp":       {"type": "command", "program": "C:/erp/notify.exe", "args": ["--event", "{0}", "{1}"]}
}
```

- **Which type to choose:** `llm` calls a model directly, without an agent framework: it works with any OpenAI-compatible API (Ollama, LM Studio, vLLM, llama.cpp, OpenAI, Mistral, DeepSeek, Groq, OpenRouter, Gemini) and with the Anthropic API. `claude`, `hermes` and `openclaw` launch those agent frameworks, which can also query the plan over MCP. `agent-cli` and `agent-http` are for your own agent.
- **Ollama:** use `"api": "ollama"` (by default at `http://127.0.0.1:11434`). Hitos then asks Ollama for the context the task needs (unless told otherwise, Ollama uses a short one and cuts the instructions) and forces the reply into the contract's shape, so even an 8B model answers correctly. With `qwen3:8b` a review takes about 30 s. If other programs share the same Ollama, the request waits its turn: give it a generous `timeoutSeconds`. `options` is merged with what Hitos sends (e.g. `{"options": {"temperature": 0}, "think": false}`).
- **Building a compatible agent:** see `agentes/CONTRATO.md`, and the instructions worth giving it are in `agentes/INSTRUCCIONES.md`.
- **Permissions:** agents and local programs are high risk and always wait for approval (`hitos approve`).

### AI reviewer

A **reviewer** looks at the whole plan: it starts from the engine's deterministic review (`hitos review`, §17), explains and prioritises it, adds what only someone who understands the project can see (dependencies that make no sense, typical missing tasks, vague or duplicate names, odd estimates) and proposes how to recover milestones at risk. Any agent works, including a local model through `llm`: the task already carries the engine's review in `context.review`.

```
hitos trigger add kitchen.hitos --recipe review-plan --agent local
hitos trigger add kitchen.hitos --recipe weekly-summary --agent local --notify mail
hitos trigger activate kitchen.hitos TR-5                # one by one, the four triggers the recipe creates
hitos run kitchen.hitos                                  # after the finish, a deadline or the status date changes
hitos approve kitchen.hitos <run>
hitos run kitchen.hitos
hitos proposals report kitchen.hitos                     # the latest report; "proposals show" shows it too
```

- **When it runs:** the recipe creates four triggers: the project finish changes, the status date changes (the weekly update, even when nothing moves), a deadline gets at risk, or a new status date leaves a task's planned start behind. If several happen in the same `hitos run`, there is a single review.
- **What it returns:** ordinary proposals, which the engine recalculates and you accept or reject, and a **report**: summary, findings (`HIT-…` from the engine, `AI-…` from the reviewer) and, with `weekly-summary`, the week's summary: headline, what moved, what needs deciding and what each person has to look at.
- **Sending:** with `--notify`, `--api` or `--publish`, the report is sent as soon as it arrives. With an `outbox` connector it lands in `.hitos-runtime/<project>/outbox/`.
- **It never invents dates:** the reviewer only quotes what the engine calculated, and the engine recalculates the impact of every proposal.
- Reviewer instructions: `agentes/REVIEWER.md`.

## 14. Import and export

```
hitos convert client-plan.mpp -o plan.hitos               # MS Project (.mpp/.mpt) through MPXJ: pip install mpxj (needs Java)
hitos convert client-plan.xml -o plan.hitos               # MSPDI (MS Project XML)
hitos convert site.xlsx -o site.hitos --start 2027-04-05 [--sheet Plan] [--calendar lun-vie-8-17]
hitos convert site.csv -o site.hitos --start 2027-04-05
hitos convert plan.hitos -o plan.xml                      # export to MS Project
hitos compare plan.hitos                                  # compare with the dates MS Project calculated
hitos progress-import plan.hitos progress-week-12.xlsx    # columns: id, %, remaining, actual start, actual finish
```

**Excel and CSV.** Columns are recognised by their header, in English or Spanish:

| Column | What it does |
| --- | --- |
| WBS / Outline level | Builds the hierarchy. Without them, the hierarchy comes from the indentation of the name |
| Name | Task name |
| Duration | Duration; 0 makes a milestone |
| Predecessors | In MS Project syntax; a number is a row |
| Resources | `Ana[50%]; Assembly Ltd` |
| Start, Fixed cost, % complete | Carried over as they are |

Every import ends with a report of what was carried over, what was approximated and what was lost.

## 15. Resources shared across projects (Thomas = Tom)

```
hitos pool new company.hitos-pool
hitos convert site.csv -o site.hitos --pool company.hitos-pool --interactive
hitos resources match site.hitos --pool company.hitos-pool                         # only shows suggestions
hitos resources match site.hitos --pool company.hitos-pool --propose-map map.json
hitos resources match site.hitos --pool company.hitos-pool --map map.json          # applies your decisions
```

- **How it looks for matches:** it compares email, name ignoring accents and case, learned aliases, nicknames (the built-in list is Spanish: Tomi, Pepe, Paco, Chema…) and similarity. Legal forms (Ltd, SL, S.A., GmbH) don't count.
- **What you can decide:** for each resource, whether it is an existing one, a new one or should be ignored.
- **What is learned is kept:** your decisions are stored as aliases in the pool, and the next import proposes them with more confidence.
- **It never merges two resources without asking,** unless the email matches, because mixing up two people would distort their workload.

## 16. Sharing a plan

**What travels in a `.hitos` file:** the whole plan, that is, tasks, dates, links, calendars, resources (with email, company and rates), assignments, costs, notes, progress, baselines, triggers, extensions (such as the MS Project data) and `computed`, the saved calculation, which also holds the costs per task and per resource. **What never travels:** credentials and connector addresses (`.hitos-runtime/`), the runtime state and the history (`.hitos-history/`).

To send the plan to a client or a subcontractor without the internal data, make a copy:

```
hitos share kitchen.hitos -o kitchen-client.hitos                          # removes sensitive data by default
hitos share kitchen.hitos -o kitchen-client.hitos --without avance,recursos  # also progress and resource names
hitos share kitchen.hitos -o kitchen-client.hitos --keep notas             # the default, except notes
hitos share kitchen.hitos -o kitchen-client.hitos --all                    # every category
hitos share kitchen.hitos -o kitchen-client.html --html --wasm dist/hitos.wasm   # a viewer that opens without the program
```

| Category | What it removes | Default |
| --- | --- | --- |
| `costos` (costs) | Rates, fixed and actual costs, assignment amounts, baseline costs, currency and every cost in `computed` | Yes |
| `emails` | Email addresses | Yes |
| `empresa` (company) | The resources' company and group | Yes |
| `notas` (notes) | Notes, descriptions and the reasons given for links | Yes |
| `triggers` | Triggers | Yes |
| `extensiones` (extensions) | Extensions, including the MS Project identifiers | Yes |
| `lineas-base` (baselines) | Baselines and the active baseline | No |
| `avance` (progress) | Actual start and finish, % complete, remaining duration and status date | No |
| `recursos` (resources) | Resource names and IDs: they become "Recurso 1" and "R1"; assignments are kept | No |

- **The original doesn't change,** and the copy can't have the same name as the original.
- **The copy is recalculated:** `computed` is new and has no costs, and the copy opens like any plan.
- **Without progress, dates may change:** the copy shows the plan as if nothing had started, and the report says how many items move.
- **The report** says what was removed, what was kept (for example, "Kept. Baselines: 1 baseline") and what remains visible: tasks, milestones, dates and, unless `recursos` is removed, the resource names. It also warns if any text that looks like an email address remains, for example in a task name.
- **In the browser:** the **Share…** button offers the same categories and downloads `<plan>-compartir.hitos`. In the self-contained HTML file you can also download an HTML copy.

## 17. Reviewing the plan

`hitos review` checks the plan the way an experienced scheduler would: it is exact and uses no AI. It exits with 0 even when it finds something; with 1 only if the plan cannot be calculated.

```
hitos review kitchen.hitos                             # findings grouped by category
hitos review kitchen.hitos --only tracking --min warning
hitos review kitchen.hitos --json                      # for other programs and agents
```

Every finding carries a code, a severity (error, warning, note), the task, a message, a hint and, in `data` (with `--json`), the numbers: days, slack, expected and reported %.

| Category | What it checks | Codes |
| --- | --- | --- |
| Structure | Tasks without predecessor (except the first activity) or without successor (except the one that ends the project); durations over 20 days; hard constraints (Must Start/Finish On, Start/Finish No Later Than); lags over 10 days and leads; payment milestones without deadline; duplicate names under the same summary; links on summary tasks | `HIT-Q021`, `Q020`, `V001`–`V007` |
| Schedule | Negative slack (error); near-critical tasks (under 2 days of slack); deadlines missed or with under 2 days of margin; project finish later than the baseline | `HIT-C010`, `V010`–`V013` |
| Resources | Tasks without resources (when the plan has resources); overallocated resources; assignments on days the resource is unavailable | `HIT-V020`, `Q040`, `V021` |
| Tracking | With a status date: should have started or finished; % complete behind or ahead of schedule (by more than 25 points). With a baseline: in-progress tasks whose finish slips, milestones slipping more than 5 days | `HIT-V030`–`V035` |

- **"Planned"** means the baseline; without one, the plan calculated without the status date (where each task would be if nothing had slipped).
- **Many identical findings** (more than 10 of one code) are grouped into one with the list of tasks, so a large plan does not produce hundreds of lines.
- **Your own thresholds:** in the file, `"project": {"review": {"maxDurationDays": 30, "nearCriticalDays": 3, "ignore": ["HIT-V007"]}}`. Keys: `maxDurationDays`, `maxLagDays`, `nearCriticalDays`, `projectSlipDays`, `milestoneSlipDays`, `progressTolerance`, `groupAbove`, `deadlineClasses`, `ignore`.
- **In the browser:** the **Review** button in the top bar shows how many errors and warnings there are; clicking it opens the panel with the findings by category and a severity filter. Clicking a task selects it and shows it in the Gantt chart. The review runs again by itself after every change.
- **For AI:** the AI reviewer (§13) starts from this review, which it receives in `context.review`.
