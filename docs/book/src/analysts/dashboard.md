# Project dashboard

Choose **View → Project dashboard** or open the **Library** and select **Dashboard**.
The dashboard includes every model in the current project, even when the Library
is filtered. It reflects unsaved edits as well as saved work.

The cards count models, activities, comments and checkpoints. Select **Dictionary entries**
to inspect the project vocabulary. The adjacent figure counts attribute definitions.

## Review documentation

1. Check **Activity documentation** for the number of activities with documentation text.
2. Select **Missing documentation only** to show models with gaps. The project totals stay
   visible while the table is filtered.
3. Click a model row or focus it and press **Enter** to open its canvas.
4. Add documentation to an activity, then reopen the dashboard to check the totals.

Each row shows documented activities against total activities and the number still missing
documentation. For example, **2 / 5** means three activities have no documentation text.
The measure checks for text, without evaluating its quality. Whitespace, XML comments,
activity names and project comments do not count as documentation.

Activities include tasks, call activities, subprocesses and the activities inside them.
An activity counts once even when shown on several diagrams. Events and gateways are
excluded. A model with no activities shows **0 / 0**. Preserved source models appear
with dashes because their XML is kept outside the editable model.
