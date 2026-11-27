# Hitos quick guide

For people coming from MS Project and working in the browser. Every change is saved automatically and can be undone (Ctrl+Z). The full guide, with the commands, is `docs/user-guide.md`.

## Getting started

- Double-click `hitos.exe`: the start page opens in your browser. To quit, press **Quit** or close the black window.
- **New plan**: name, start date, working time, currency and, if you like, another plan or a template to start from.
- **My plans**: open, rename, duplicate, save as template or delete (it goes to "Recently deleted" and can be restored). Each plan shows its finish, its slip against the baseline and whether someone is editing it.
- **Import**: an MS Project XML file (File › Save As › XML Format), or an Excel or CSV table with names and durations.

## From MS Project to Hitos

| In MS Project | In Hitos |
| --- | --- |
| Typing in the table, Insert, Delete | The same. The empty last row creates tasks |
| Indent (Alt+Shift+→) | Tab on the name, or the Indent button |
| Link tasks (Ctrl+F2) | The same; also by dragging the small circle at the end of a bar |
| Task Information (Shift+F2) | The same; also double-click the row number |
| Resource names `Ana[50%]` | The same, or double-click the cell for the picker with filters |
| Resource Usage | **Resource usage** button, next to **Gantt** |
| Level All | **Level resources** in the Resources panel |
| Set Baseline | **Baselines** panel |
| Update Project | Status date and **Update through** in the toolbar |
| Tracking Gantt, progress line | **Display** row: baseline, progress line |
| Timeline | **Display** row: Timeline |
| Recurring Task | **Recurring task…** button |
| Find | Ctrl+F |
| Copy and paste tasks | Ctrl+C / Ctrl+V, also between plans |
| Notes | Right-hand panel or Task information |
| Print, save as XML | **Print**; **Export** (MS Project, CSV, .hitos) |

## Fast editing

- Typing over a cell edits it; Enter moves down, Tab to the next cell.
- Pasting several lines from Excel onto a name creates one task per line (with the duration if it is in the second column).
- Dragging a bar moves its start; its right edge changes the finish. Dragging the row number moves the row.
- Ctrl+D copies the first selected row's value into the others; Ctrl+Enter applies what you type to all selected rows.
- Click a column header to sort; the **Filter…** box keeps only the rows containing some text.
- Right-click a row: insert, copy, cut, paste, indent, link, resources, information.
- F1: every keyboard shortcut.

## Resources

- Each person's group or department is set in the Resources panel; the picker filters by group, internal or external, and available in those dates.
- A supervisor is assigned to the whole phase: they work that percentage over the whole span of the phase.
- **Resource usage**: each person by day, week or month; red where they go over their capacity.
- **Weekly**: this week's and next week's tasks with who does them, who is responsible and a status (done, in progress, late, waiting, blocked); by responsible or by resource, one email draft each.

## Tracking

- Set the **status date** and each task's **% complete**; **Update through** marks what should be done.
- With a status date and a baseline with costs, the **Earned value** card shows SPI, CPI and the estimate at completion.
- **Review** points out tasks without a successor, overallocated resources, dates at risk and more.

## Saving and sharing

- Every change is saved to the `.hitos` file. **History** shows every change, who made it and when, and lets you go back to a version or compare it.
- **Share…** downloads a copy without sensitive data (costs, emails, notes).
- **Status report** prepares a summary to print or save as PDF.
