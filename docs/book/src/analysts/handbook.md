# Share a project handbook

Choose **Export → Export project handbook (HTML)…** in the document header. Review the
export report, confirm and save the file. Open the resulting `.html` in a browser. All the
diagrams, text and styling live in that file, so readers can open it offline without ProcessCraft.

**Check the whole file before sharing.** It covers the current project, including changes
you have yet to save. It includes every document, the entire dictionary, activity comments
with author names, contact details and attribute values. Generate a new copy after editing.

## Reading the handbook

- [Process maps](process-map.md) come first. Select an item that opens a model to jump to it.
- Choose a document in the contents. Select an activity on its diagram to jump to the details.
  **Back to document** returns to the diagrams.
- Read activities grouped by process and subprocess. Activity entries follow model order.
  Use the arrows in the diagram to follow a particular path.
- Each entry includes the recorded documentation, owner, contact, systems, documents,
  attributes with units, and responsibilities. **R** means responsible, **A** accountable,
  **C** consulted and **I** informed. See [Conventions and RACI](conventions.md).
- Use your browser’s **Find** command to search. **Print** uses a compact stylesheet.
  Choose **Save as PDF** in the print dialog if your browser supports it.

## Scope and limits

The diagrams use the light appearance without canvas overlays. Documents with retained
extensions or preserved source have an omission notice in place of their diagrams. The
handbook only lists activities available in the modeled process. It leaves out original
XML, attached resources, checkpoints and comments on non-activity elements. URLs appear
as plain text. Structured documentation contributes its text content.

The maximum HTML file size is 64 MiB. Keep the original `.processcraft` file for editing.

## Export from a script

Run `processcraft-cli export-handbook project.processcraft --out handbook.html` to review
the export notices. Repeat with `--acknowledge-diagnostics` to write the handbook.
Add `--overwrite` only when replacing an existing copy.
