# Process maps and linked models

A process map shows the processes of an organisation on one page and opens the models behind them.
From a model you can go further down, into the processes it calls and into its collapsed
sub-processes, and come back the way you came.

## Draw a process map

1. Open the **Library** and select **New process map**, or run that command from the
   [command palette](command-palette.md).
2. In the outline beside the drawing, select **Add** next to **Management processes**,
   **Core processes** or **Support processes**.
3. Type the item's name and description. The drawing follows; you do not place anything by hand.
4. Under **Opens**, choose the model or the other map the item leads to. An arrow marks items that
   open something.

**Add inside** puts a smaller item under the selected one, up to four levels deep. **Move up**,
**Move down** and **Move to…** change the order and the band. To rename the map, select its name at
the top of the outline. Every edit is one undo step.

Maps are listed in the Library and in the project panel, where they can be moved to folders and
deleted. **Export** writes the map as SVG, PNG or PDF. The [project handbook](handbook.md) starts
with the maps, and their items link to the models. A map is a ProcessCraft document: it is not part
of a BPMN export.

A map holds up to 200 items and a project up to 100 maps.

## Link models

Select a call activity or a collapsed sub-process and choose a model under **Link to process…** in
the **Properties** panel. For a call activity ProcessCraft also fills in the called element, when the
other model has the names BPMN needs for it, so the link survives a BPMN export.

A call activity whose called element is a process of the project opens it without a link. So does a
collapsed sub-process that has its own diagram.

## Open and return

Elements that open something carry a small arrow in their lower right corner.

| To | Do this |
|---|---|
| Open the linked model | Click the arrow, press `Enter` on the selected element, or `Ctrl`+double-click it |
| Return | `Alt+Left`, **Back**, or a name in the trail above the title |
| Walk a map with the keyboard | `Up` and `Down` select an item, `Enter` opens it, `Delete` removes it |

A plain double-click still edits the label. Unfinished edits are applied before the other model
opens; if one cannot be applied, you stay where you are.

## Delete a model that others open

**Delete model…** in the Library lists every element and map item that leads to the model before
anything is removed. Links to it are removed with it. Call activities that call it and map items that
open it stay, and appear in the **Problems** panel, where a click takes you to each of them.
