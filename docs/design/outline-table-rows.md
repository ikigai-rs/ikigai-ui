# A short way to write a table row in the outline (ledger #5397)

The outline spells each table cell as its own line: a 3-column row is four lines (a `group` line
and a `text` line per cell). That is a good size for forms and wordy for tables. This note
settles a one-line spelling for a row that reads into exactly the same model, then measures it.
It does not depend on reading OpenUI (#5387).

## The measurement

`scripts/outline-table-tokens.py` writes three spellings of the two concrete tables the crate
ships as models and counts them with **tiktoken 0.14.0, encoding `o200k_base`**
(`python3 -I scripts/outline-table-tokens.py` with tiktoken installed):

- **A, long.** Today's form: `group label=… header=…`, then `text content=…` per cell.
- **B, pipe row.** `| cell | cell | label=… header=…`.
- **C, row word.** `row label=… header=… : cell cell`, cells separated by spaces.

| Table | Spelling | Tokens | Bytes |
|---|---|---|---|
| fruit, 2 columns, 2 rows (`assets/example/table.json`) | A long | 50 | 179 |
| fruit | B pipe row | 34 | 111 |
| fruit | C row word | 32 | 111 |
| contact edges, 3 columns, 8 rows (the scene's replacement, `assets/example/scene.json`) | A long | 247 | 940 |
| contact edges | B pipe row | 156 | 548 |
| contact edges | C row word | 140 | 532 |

The ledger's claim holds in direction: the long form costs about 1.5 times as much as a row
shorthand (247 against 156 here; the item measured 267 against 162 with OpenUI, on a table and
a tokenizer this note does not have). Most of what remains in B goes on each row's `label` and
`header`, which the model requires (a `group` needs `label`); the shorthand does not drop them,
because both forms must read to one model.

C is a little cheaper on these tables only because their cells are one word each. A cell of
two words ("Row 1", "Field notes") must be quoted in C and need not be in B, so B wins on real
prose and on hand-writing. C's `:` would also have to be quoted wherever a cell holds one, as
an IRI cell does.

## Decisions

1. **The separator is `|`, and a cell that holds one is quoted.** A short row is a line,
   directly under a `table`, that opens with `|`. Each cell ends at the next `|`, and the cells
   end with a `|`. Then come the row's own `key=value` properties, read exactly as on any line:
   `| Apples | 3 | label="Row 1" header=row`. A bare cell is trimmed. A cell that holds `|` or `"`,
   begins like `key=`, or keeps its outer spaces is written `"quoted"`, with the outline's one
   quoting rule (`\"` and `\\` escape), so there is no second escape to learn. A cell is never
   empty: the model refuses an empty `text`, in either form. The `key=` rule is what lets the
   properties follow the cells without a second separator.
2. **A cell that is not plain text makes its whole row long.** A short row's cells are `text`
   nodes and nothing else, and a short row takes no lines under it. A row with a link or a
   status in it is written long, and long and short rows mix in one table. We could have
   allowed a long-form cell inside a short row, but that would put a second grammar inside
   one line, and the long form already says it.
3. **A row with too many or too few cells is refused, naming its line.** A short row is
   checked against its table's first row, short or long: `… line 3: this row has 3 cells; the
   table's first row, line 2, has 2`. Long rows are not checked, so every outline that
   compiled before still compiles.

Every refusal is `InvalidArgument` with the screen and the line:

| Fault | Sentence |
|---|---|
| a row with more cells than the first row | `this row has {n} cells; the table's first row, line {m}, has {k}` |
| a row with fewer | the same, `1 cell` in the singular |
| a line under a short row | `a short row takes no lines under it; write the row long to give a cell more than text` |
| a short row not directly under a table | ``a short row `\| … \|` belongs directly under a table`` |
| no closing `\|` | ``a short row ends with `\|` `` |
| an empty bare cell | `cell {n} is empty; a cell holds text` |
| a `"` inside a bare cell | ``cell {n}: quote the whole cell to hold a `"` `` |
| text between a quoted cell and its `\|` | ``cell {n}: a quoted cell ends at its quote, then `\|` `` |
| an unclosed quote, or another escape | `cell {n}: the quote is not closed`; `cell {n}: only \" and \\ escape in a quoted cell` |

The row's properties are refused as on any line (`a group has no property …`, a `header` not in
`model::SCOPES`).

## What does not change

The long form stays valid. The model is unchanged, and so is every face. Nothing prints an
outline: the s-expression printer (`sexpr::print`) is the only printer, and it is untouched.
If an outline printer is written, it prints the long form. The s-expression front end has no
short row. A ui-config's outline (`config::parse`) reads its screen bodies with the same parser,
so it has short rows too.
