# kessler — design

how the window looks and moves, written down so that each new part — the
radio, the podcasts, whatever comes next — takes it over instead of making
it up again.

**the measure is the music view.** where something new has to decide how far
apart, how big, which tone, how it moves: look at how the library's columns
do it, and do the same. this file says what that is; the numbers live in the
code under the names given here, and the code is right where the two
disagree — then fix this file.

## the idea

- **like a telephone book.** order comes from the cut of the type, its tone,
  its spacing and its indent — not from lines, frames or buttons. the one line
  is the timeline — and its small likeness under a begun episode's picture,
  how far it was heard (`heard_line`: `RULE_THIN`, `rule` with `mid` over it,
  the picture giving up `HEARD_ROOM` at its foot), as the iphone app (unreleased) has it. no
  boxes around groups, no dividers between rows.
- **one view, made as good as it can be.** no second arrangement to switch to.
- **quiet until touched.** an action word shows under the pointer, not all
  day (`archivieren`, `entfernen`, `leeren`, `aktualisieren`); a head that
  does nothing does not light up. the extent mark beside a list, and the
  artists' letter bar in its place, come only while the pointer is over the
  column.
- **a register** over a list in the alphabet's order: the first letter, in
  `Label` and the heads' color, a block's air before each — as the
  podcasts' days stand over their episodes. only while the list is a–z or
  z–a.

## type

| role | for |
|---|---|
| `Content` | rows: names, titles |
| `ContentBold` | the chosen row, a record's or episode's title |
| `Label` | heads, facts, words at a row's end, the masthead |
| `Figures` / `FiguresLabel` | numbers: track numbers, times, counts — in muto its tabular figures in the words' cut, as on the iphone (unreleased); elsewhere the mono cut |

- a row's facts under its title — a record's tracks · year · genre ·
  bitrate, an episode's podcast · day, a station's land · genre — in
  `Label`, in the color `flac` has beside a title (`RowState::secondary`,
  `faint` on an unmarked row); who made it, where it has a line of its own,
  in `Content`, the second tone.
- from a title to the first line under it: a heading's line step,
  `row · head_line()`, baseline to baseline — in the music, the radio and the
  podcasts alike. a record's head and a podcast's head set
  their title, the name under it and the facts the same way: title in the bold
  cut and the ink, the name in the plain cut and the second tone, the facts
  small in the third, each a heading's step under the line before
  (`podcast_col::title_lines`, as `tracks::album_head`).
- small lines one under another stand `text::SMALL_LINE` apart (the label
  size at `SMALL_LEADING`, 1.5 — a little more open than the reading size's
  prose at 1.32; small prose is set the same): a station's facts, an episode's lines, the narrow
  window's names.
- emoji in titles, chapters, names and notes take the text's own color, as on
  the iphone (unreleased): the machine's color picture turned into a mask,
  its light parts in the ink on a dark ground, its dark parts on a light one
  (`gui/emoji.rs`). never a color of their own.
- figures stay regular whatever the row does; bold digits only make a column
  uneven.

## tones (`Palette`)

one color for each kind of word, the same in every scheme — the colors
serve the system, so a head reads as a head and a fact as a fact whichever
scheme is on:

| kind | for | tone |
|---|---|---|
| head | column heads, heads inside a column (`mitglieder`, `hören`, `heute`, `aus wikipedia`) | `heading()` |
| name | a record, a track, an episode, a member | `ink` |
| second name | the artist under a record, the podcast under an episode | `mid` |
| facts | years, counts, bitrate, day, length, `auch in …` — small | `faint` |
| reading text | wikipedia, an episode's or a podcast's description | `ink` |
| action | `abspielen`, `herunterladen`, a name in the library to click | `mid`, the ink under the pointer |
| note | empty lists, explanations in the menu | `faint` |
| what plays | the track, the episode, the station — and news | `accent` |

- every scheme names its own `heading`, apart from `faint`, `mid` and
  `accent` (the test `the_heads_stand_apart` holds it there): a head in the
  facts' color read as one more line of facts.
- `accent` is not for decoration, nor for a view that is chosen.
- `ground`, `rule`, `field`, `hover`, `marked()` — the surfaces.
- the sharpest tone (ink, accent or mid, whichever stands out most from the
  ground: `sharpest()` in timeline.rs) for marks that have to be seen on the
  timeline — the chapters' strokes. the timeline itself has two tones only,
  heard and not heard, as with music — no tint per chapter. with the chapters
  as discs (`kreise`) the one playing has a third: `heading`, or `ink` or
  `mid` where that is too near the accent (`playing_disc()`). a disc's number
  is the disc's own color taken towards the ink (heard: the ground) only until
  it reads, 3.5 : 1 (`quiet_on()`); pointed at, disc and stretch have the same
  quarter of the ink over them (`LIT`). their numbers
  with `pfeil` are all `ink`; the arrow alone, in the accent, tells which.

## rows and states (`RowState`)

- height `m.row`, its text on the row's line (`text::row_line`), air
  `ROW_AIR` 4.
- **two corners**: every row's plate — hover, keyboard, menu, right-click
  menu, a record's head, an episode's row — rounds by `ROW_RADIUS` (4), a
  little more than what can sit inside it: a picture, a field, a word's own
  plate round by `MARKER_RADIUS` (2). The same corner outside as in looks
  pinched.
- **hover**: the light plate (`hover_colour`), fading in over `HOVER_FADE`
  0.08 s. pointed at from elsewhere (`pointed`) wears it too.
- **chosen / active**: the darker plate (`marker_colour`) where the column
  has the keyboard (`selected` + `focused`); bold where it has not. the plate
  comes and goes over `HOVER_FADE` as the hover does, and a name's color
  crosses over in the same time when it changes — to the ink as it is
  chosen, to the accent as it starts to play (`eased_colour`); a row first
  scrolled into sight stands in its color at once.
- **pages** — the side's columns, an episode's and a station's — have the same darker
  plate under the keyboard, on whatever there a click does something to: a
  row, a word, a link in the text, a band's name (`page_keys::stop`). the
  word on it is in the ink, as under the pointer; not in bold, which says
  what is chosen. it comes with the keyboard only: a click leaves no plate
  behind. everything new that can be clicked on a page calls `stop`, or the
  keyboard passes it by. where a page scrolls, the mark of how far shows as
  long as the keyboard is in it.
- every scheme but rgb has its marker a little quieter and its hover a
  little stronger than drawn (`Palette::plates_retuned`), so the two plates
  sit nearer each other: where the hand is, and what it passes over.
- **playing**: the arrow before the name (`lead_arrow`, sliding in over
  `ARROW_SECS` 0.16 s) and the accent — the track, the episode, the station,
  and the artist or podcast whose it is.
- **views** over the names — `alle`, `zuletzt hinzugefügt`, `zuletzt gehört`, `lange nicht
  gehört`, `kompilationen`, `genres` over the artists; `alle`, `offen`, `heruntergeladen`, `gemerkt` over the podcasts —
  are muted, in the second tone: they are not names. chosen, they have the
  arrow (and the darker plate where the column has the keys), never the
  accent. a chosen name is bold and on the plate, no arrow. under the
  views in a column of their own (`navigation`) stand more blocks with only
  air above them, no head: `listen` and `warteschlange`, then the side's
  columns, without their keys. they are set
  like the views, but are switches: the arrow while the column stands there,
  whatever view is chosen, and never the plate.
- **chosen** is in the ink and the bold cut in every list — a played row of
  a queue, a station heard alike; only a row whose file is gone stays in
  the second tone, and a view over the names (`alle`, `zuletzt hinzugefügt`,
  `kompilationen`, the podcasts' `alle` and the like) keeps its second tone,
  arrow and word alike, bold.
- the darker plate goes where the last click went: on what is chosen in the
  column clicked last, nowhere else — the others keep their arrow, accent or
  bold.
- **muted** (heard, a view's name): second tone, chosen or not.
- the first words under a column's head — the artist's name in
  `informationen`, the show on now, a record's name in a head without its
  cover — stand on a row's line, as every other column's first row does,
  however many lines they wrap to. **spent** (played,
  archived): faint; an archived episode's picture under a veil of the ground
  (`ARCHIVED_VEIL` 0.6).
- **a choice, which way it runs decides its mark**: words side by side —
  the masthead's switch, the menu's tabs along the top, the equalizer's
  `an`/`aus` and its settings — mark the chosen one with a line under it
  (`paint_underline`), the word in the ink and the rest in `mid`, no color
  of its own. the underlined one wears no plate, line and plate together say
  one thing too much; the others do under the pointer. where the keyboard
  stands on it, its line is heavier (`paint_underline_heavier`). rows down a
  column — names, views, the menu's tabs down the
  side — mark it with the arrow before it (`lead_arrow`). never the accent
  alone: the accent is for what plays.
- **a setting shows its answers** (`menu/choices.rs`): side by side at the
  row's right, on further lines flush right where they do not fit, never one
  at a time to be clicked round. the answers to a heading of their own, with no
  label at the left, begin at the left edge under it
  (`choices_under_heading`). only on and off is a single word. what wants
  to be seen before it is chosen has a page of its own with a preview at its
  top (`menu/pages.rs`), and its row ends in `→`.
- a long name scrolls under the pointer rather than ending in „…"
  (`cell_text`), fading at its ends (`EDGE_FADE` 22).
- a queue row: the title, and the artist at its end — always, as wide as the
  name up to 0.4 of the row, cut only where the name itself is longer; the
  title takes the rest and fades out (`queue_row`).
- a song heard on the radio: the artist in `Label`, `faint`, `MARK_GAP` after
  the title, as on a compilation's track; where the two do not fit whole on one
  line it stands under the title (`fits_beside`). asked of the row at rest, so
  a word coming up under the pointer moves no row.
- numbers before titles in the number column (`TrackColumn::Number`, 26 wide,
  `number_gap`) — tracks of a record, chapters of an episode.
- the word at a row's end (`row_ahead`, `point_at_word`, `on_the_word`):
  the figure at rest, the action word under the pointer — in the second
  tone on its row, in the ink with the pointer on the word itself — a hand
  over it.
  taking something out asks in the word itself: `entfernen` becomes
  `wirklich?` on the first click, and the second does it (`removal_word`,
  `really`) — no dialog.
  the action word stands in the middle of the row's plate by its small
  letters (`text::on_x_middle`): the middle of its x-height on the middle of
  the plate — at a row's end, „kopieren" beside a name, the menu's
  „entfernen".

## columns

- **as wide as each other** at every start (`even_columns_again`); a drag on
  a gap holds until kessler is quit; a double click on a gap shares the row
  out evenly again. least widths `MIN_NAME_COLUMN` 110, `MIN_TRACK_COLUMN`
  240; `CELL_GAP` 20 between cells, `m.column_gap` between columns.
- **heads**: `Label` in `heading()`; `heading` where the head does something
  (closes, follows), `still_heading` / `still_heading_with` where only the
  word at its end does — then no plate on the name. a count at the end
  (`58`, `noch 6`) is in `heading()` too, read with the name beside it; a
  word there that offers something is `mid`. a count at rest at the end
  becomes the word under the pointer (`leeren`). air under a head
  `HEAD_AIR` 6; between blocks `BLOCK_AIR` 8.
- **`wechseln`**: a column that takes turns with others offers it at the far
  end of its head, under the pointer only (`side_heading`), before a `leeren`.
  the choice stands in the column in place of its contents, as rows with the
  arrow at the one there now and the key at the end (`side_choice_column`) —
  nothing is laid over the window and nothing moves.
- **navigation items** (`navigationselemente` in the menu) stand over the list they belong to: `mid`, one row each, the
  arrow at the one chosen, `BLOCK_AIR` before the names. with `[ui]
  filters_over_head` they stand over the column's head instead, the small
  letters of their first row as high at their tops as those of the heads
  beside it, twice `BLOCK_AIR` and a line of `Label` before the head (both
  `over_head_air`), so it goes with the names; they scroll away,
  the head docks on the heads' line and the names fade out under it
  (`head_in_list`), a register's letter held right below. the letter bar keeps
  under the head as it stands at rest. with `[ui]
  filters_apart` the same rows are a column before every other, headed
  `navigation` (`filter_col.rs` draws both); the columns after it are dealt out
  as in a window that much narrower. no room for it, and they are over the
  list again. by the keyboard an item holds while a row beside it is only
  stood on: that row bold on the darker plate, the item bold with its arrow.
  in the column itself the keyboard's mark moves without setting anything:
  the row marked has the darker plate, the item set its arrow.
- **a row that holds more rows opens a column**, never a run of them under
  itself: what stands below would be pushed out of sight. `genres` over the
  artists opens theirs between the names and the records, right before what it
  narrows (`genre_col.rs`), drawn as the names are, `alle` first. it takes its
  room out of the track list down to its floor, and only then a little from
  every other column (`theme::give_way`), so opening and closing it moves as
  little as can be; where all columns are alike it is one of them.
- **closing**: a column replaces the one in its place, and closed the place is
  gone too (`close_beneath`) — nothing comes out from under it.
- **section heads inside a list or a page** (`heute`, `diese woche`,
  `älter`, `kapitel`, `aus wikipedia`, `mitglieder`, `hören`) in `Label` and
  the heads' color (`heading()`), with a block's air before each but the
  first.
- **edges fade** instead of cutting: at most `FADE_HEIGHT` 20 at top and
  foot, growing in — deeper and stronger together — over the first
  `FADE_GROWS_OVER` 48 points that go under the edge, along an eased curve
  with no edge of its own; under the last row `LIST_END_AIR` (the fade's
  height), so the end reads as an end.
- **plates that answer the hand** — a word's under the pointer, the heads'
  offers, the status, the switch's drop plate — have the rows' corner,
  `ROW_RADIUS`; pictures, fields and the marks of what is typed keep
  `MARKER_RADIUS`.
- **empty**: one sentence in `faint` saying what would be there and how it
  gets there.

## movement

- a column coming or going **slides**: `slide` / `slide_for`, `FOURTH_SLIDE`
  0.22 s, eased out (`cubic_out`) — the others give it room as it comes, and
  it is drawn at its whole width, seen through the room it has so far (the
  library's fourth column, the radio's side, the podcasts' queue). the same
  for a column that comes because something was chosen in a list: the
  records beside a genre or a name, the stations beside a land or genre, the
  episodes beside a podcast under `alle abos`, an episode's page beside the
  episodes. where nothing is chosen the column is not there: no empty one
  with a sentence saying what to click. one exception: with the navigation
  items over the podcasts (`über den künstler:innen`) all three of the
  podcasts' columns always stand, the page saying in one sentence what a
  click does until an episode is chosen.
- a column that only **stands in another's place** — a navigation item opening where
  the one before stood, a search typed, the genres opened where the records
  were — changes at once, without sliding. an item chosen that leaves a
  column fewer (after a genre, a name, a land or a podcast was chosen)
  slides it out.
- a narrow window's strip of columns slides by its offset over 0.22 s.
- a record's head whose words go from beside its cover to under it (or
  back) as the column narrows or widens does it over the same 0.22 s: the
  words fade out where they were and in where they go, the cover moves, and
  the head's height eases, so what stands below follows rather than jumps
  (`tracks::heads_stack`).
- the timeline and the volume swell under the pointer over `SWELL_TIME`
  0.13 s; their knob grows out of the line. with a face whose ends are square
  the rules' corners are broken by half a point (`RULE_CORNER_CUT`), a pixel
  on a sharp screen — less hard, not round.
- a name turning bold thickens over `WEIGHT_SECS` 0.12 s.
- scrolling: no bars; a flick coasts `KINETIC_DECAY` 0.15 s, which is also
  how far the rubber band stretches at a list's end.

## marks and plates

- **badge** (`badge`, `badge_centred`): ink plate, ground type, `BADGE_PAD`
  7 × 5, `BADGE_AWAY` 10 from what it belongs to, kept `BADGE_EDGE` 16 from
  the window's edges — the drag count, the volume's figure, the timeline's
  second while scrubbing, a chapter's number and name (compact header).
- **drop line**: a hair of 2 in the ink where something carried would land.
- **corners**: `MARKER_RADIUS` 2 for every plate.
- **pictures**: screened (dithered) as the covers are, `picture_at` for a
  square, `wide_picture` for any shape — in its own proportions, a picture
  taller than allowed narrower rather than squeezed; decoded on a thread and
  kept small.

## the masthead

- controls `CONTROL_GAP` 28 apart, keys `KEY_SIZE` 22 on a `RING_STEP` grid;
  at rest in `mid`, under the pointer in the ink on the hover plate, on in the
  accent — every control, wherever it is (`Key`, `key_colour`).
- the switch's words in the order of their keys: `1` musik, `2` radio, `3`
  podcasts, `4` ipod. no figures beside them.

## words

- lowercase, german first (english and japanese in `src/lang`), the
  window's own words for things: `merken`, not „favorit"; `einreihen`, not
  „zur playlist".
- a setting's answer is a word, not a switch: `an` / `aus`, `ausgegraut` /
  `ausgeblendet`.
- what a switched-off setting governs is not there while it is off, rather
  than grayed out.
- the parts of kessler always in one order: `musik`, `radio`, `podcasts`,
  `ipod`.
- a sentence that explains sits under the rows it is about, in `faint`
  (`explanation` in the menu).
