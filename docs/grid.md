# Resource table

Open **Таблица ресурсов** in the administrator's full workspace (/admin?workspace). This is separate from the child table, lightweight editor and existing group actions. It uses the loaded site, not a server-side cursor.

## 256 · Add a configurable cross-branch resource table

The table excludes trash and restricted rows. Search ID, title or slug; toggle columns; open an editor by title. Publication shows the stored flag, not effective public visibility. Selection persists across filters and 25-row pages. Clear it explicitly before switching tasks. The existing group dialog excludes the homepage.

## 257 · Display local TV values in selectable resource columns

TV columns show stored local strings, not inherited defaults or rendered markup. A dash means no local key; an explicit empty string stays blank. Long values are abbreviated in cells. Open the document for full values.

## 258 · Combine two column filters and stable sort priorities

Two ordered rules intersect with search. Use case-sensitive equality or case-insensitive substring; blank terms disable filtering. Sort independently in either direction. Local number TVs use browser numeric precision, other columns use Russian natural ordering. ID breaks ties.

## 259 · Save three private table views per manager account

Save or reopen columns, search and rules in one of three numbered slots (8192 encoded bytes each). Loading clears selection and skips deleted columns. Uses the existing per-account preferences, last save wins. Do not enter secrets: search terms persist in the management database.

<!-- next -->
