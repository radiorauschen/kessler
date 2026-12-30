# kessler — the manual

everything kessler does, in detail: the window, the ipod, the config keys and
why things are the way they are. the short version is the [readme](../README.md).

## build

needs a rust toolchain (`rustup`, stable).

```sh
cargo build --release
./target/release/kessler --help
```

on a mac the window is drawn through metal (wgpu), elsewhere through opengl
(glow): on a mac opengl is a layer apple translates into metal itself, and
drawing into metal directly holds some 40–50 mb less. the menu's head says
which, small after the version number: `· metal` or `· opengl`. on linux the
other way is built in as well, to compare: `KESSLER_GRAFIK=wgpu kessler gui`
(or `=vulkan`) draws through wgpu, and the head says `wgpu · vulkan` — or
`wgpu · gl` where the machine has no vulkan. it makes the program some 5 mb
larger.

`cargo test` runs the tests. `./bundle/smoke-tags.sh` (needs ffmpeg,
ffprobe and python3) is the smoke test of tag editing on real files: it
builds a small library in every format and tag shape kessler reads — mp3
with id3v2.3, id3v2.4, id3v1 only, names only in the id3v1, a broken frame;
flac on two discs, m4a, ogg, opus, wav, aiff, aiff-c — in a
temporary folder, scans it into a fresh database and edits it the way the
window does: one title, a whole album, an album renamed (its files follow
into a folder of the new name), an artist, disc and track numbers, japanese,
an emptied field, covers into every format. after every step it checks the
database's integrity, that every row is a file and every file a row, that
every file still decodes as long as it did, and that nothing it did not edit
has changed; then a second scan, which must find nothing new. a second part
does the same to eighteen weird and broken files — cut short, garbage in
front, empty, not music at all, a tag bigger than the file, two tags,
id3v2.2, utf-16 and latin-1, control characters and emoji, frames kessler
does not know, an ape tag, a huge cover, a read-only file, an odd file name:
each one an edit and a cover must either land cleanly or leave byte for byte
as it was, and iTunes' own frames (lyrics, rating, its loudness comment)
must survive.

platform notes:

- **macos** — nothing extra; audio goes through coreaudio.
- **linux** — needs alsa headers: `sudo apt install libasound2-dev` (or
  `alsa-lib-devel` on fedora). `./bundle/install-linux.sh` puts it in the
  start menu — see „on linux, and on a raspberry pi" below.
- **windows** — nothing extra; audio goes through wasapi.

## privacy

(written down here and in the readme; it was so from the start.)

kessler collects nothing. there is no telemetry, no analytics, no crash
reporting, no account and no advertising, and nothing about you or your
library is sent anywhere on its own. it goes online only for something you
asked for, and only to the place that has it:

- **covers, years and genres:** when you ask for them — cover art archive,
  the itunes store and deezer for covers, musicbrainz for years and genres.
- **artist information and lyrics:** while their column is open —
  musicbrainz, wikidata, wikipedia and last.fm for the artist, lrclib for
  the words.
- **radio and podcasts:** only once switched on — the stations and feeds you
  chose, radio browser when you search for a station, apple's podcast
  directory when you search for a podcast. while a station plays: its logo
  from its site, what it plays next from the station's own page where it
  has one (nts, spinitron), and, with `cover des titels suchen`, the
  playing song's artist and title asked of the itunes store for its cover.
  a podcast's episodes come from wherever its feed points, often through
  the publisher's counting service.
- **last.fm:** what you play is scrobbled only once you have signed in.
- **abgleich:** nothing goes online — the file lies in a folder you chose,
  and whatever keeps that folder alike carries it.
- **updates:** checked only when you click the row under `über`, or at
  each start once that is switched on — one question to github.

each request carries only `kessler` and its version as its name; nothing
that tells you, your computer or your installation apart goes with it.
like every connection, each shows the server your address on the network.

everything goes through `curl`, with certificates checked, and only over
`http` and `https`, also where a server sends kessler on elsewhere — a
search, a cover or a picture asked over `https` stays on `https`. an
address in a feed cannot have a file of your computer read, nor be taken
for an instruction to curl. the settings file, which holds the last.fm key
once you have signed in, can be read by your account alone.

services that ask for a pace get it: musicbrainz one question a second,
apple's search one every three seconds, last.fm and lrclib a little apart.
a service that answers it is busy is asked again after a pause, as long as
it says to wait where it says so, and for the next few minutes three times
as slowly. only then does the window say so: `für alle überlastet` where
musicbrainz says it is full for everyone, `zu viele fragen von diesem
anschluss` where the questions from your connection are too many — two
kesslers running at once, or another program asking it at the same time.

## usage

```sh
kessler                      # open the window (so does `kessler gui`)
kessler scan ~/Music         # import a folder into the library
kessler scan --prune         # rescan configured dirs, drop missing files
kessler stats                # track/artist/album counts
kessler paths                # where the config and database live
kessler -v scan ~/Music      # -v info, -vv debug (logs go to stderr)
KESSLER_LOG=kessler::ipod=debug kessler gui   # a log filter of its own

kessler ipod list            # find mounted ipods
kessler ipod info            # capacity, track/playlist counts
kessler ipod tracks          # what is on the device
kessler ipod playlists
kessler ipod sync            # show what a sync would copy
kessler ipod sync --apply    # actually copy
kessler ipod sync --apply --transcode   # convert flac/ogg to mp3 on the way
kessler ipod backup          # copy the itunesdb aside
kessler ipod report          # the report the device column saves, printed

kessler toggle               # play or pause the running window (linux)
kessler play | pause | stop | next | prev
kessler now                  # what it plays, as one line, for a status bar
```

the `ipod` commands take a mount point (`kessler ipod info /Volumes/IPOD`) and
fall back to the single connected device when there is exactly one.

scanning is incremental: a file whose mtime matches the stored one is skipped,
so rescanning a large library is cheap. while the window reads the library,
the foot says so quietly with the other work going on in the background —
`zähle dateien…`, then `lese ein 2.904 / 8.497 34%` — and what the foot says
comes in quickly and goes slowly, so there is time to read it.

the window's scan — at start, and on „jetzt neu einlesen" — also takes out
tracks whose files have gone from the music folders. a music folder that is
not there, or holds no music at all, is left alone: that is an unplugged disk,
not a library to empty. tracks brought in from outside the music folders are
never judged.
a music folder is matched both as it was entered and as the disk spells it,
so one entered through a link or with a capital the disk does not have is
cleaned up the same way — and read from the disk's spelling, so its unchanged
files are skipped as anywhere else. a file renamed only in its capitals (which
on a Mac still opens under the old name) stays one track: the scan folds the
old row into the new name, with its plays, stars and places in lists. a file
in icloud drive that „optimize mac storage" moved off the mac (up to macos
13, where only a hidden `.name.icloud` stands in its place) is not taken for
gone: its track stays, and playing it fetches the file, with the next tracks
of the queue. right-click tracks → `aus der bibliothek` takes out
those whose files are gone at once (grayed while every file is still there;
the files themselves are never touched). hidden files and folders — the `._`
twins macOS writes on exFAT and network disks, `.Trashes` — are not read.

the tag editor (`e`) has the names, year, number, disc and genre, and
after them what itunes shows under „info" besides: composer, grouping, bpm
and comment. those four are not in the database; they are read from the
files when the editor opens (not for a selection of more than 400 tracks:
then they start empty and are written only where something is typed). the
comment is the one without a description — itunes' own comments, such as its
loudness („iTunNORM"), are left alone. an mp3 with only an id3v1 or an ape
tag gets an id3v2 beside it, which has room for all of this.

every write goes into a copy first. the copy replaces the file only if it
reads cleanly, plays as long as before, every edited field reads exactly as
typed, and every other field as it did; otherwise the file stays as it was
and the status line says which field would have changed. the id3v1 at the
end of an mp3 is written in latin-1, cut at thirty characters.

editing tags moves a file filed as `artist/album/file` inside a music
folder to the folders of its new artist and album, and removes the old ones
once they are empty. the file's own name changes with the title and number
only if it is the name kessler would have given it (`01 title.mp3`), so an
itunes `1-01 …` keeps its own. anything arranged by hand stays where it is.
the track keeps its lists, its plays and its place in the queue.

music.app keeps a library of its own, with its own copy of every tag and
every file's place. on a mac kessler tells it: a file kessler moved is
pointed at its new place, and every file kessler wrote tags, a year, a genre
or a cover into is read again (music's `refresh`), so music shows what the
file now says. the track is found in music by its title and then known by its
file, before anything moves. music is only asked while it is running — or
always, with `und an music.app` on, which starts it if need be.

## config

written on first run to `~/.config/kessler/config.toml`
(`~/Library/Application Support/kessler/` on macos — `kessler paths` prints
the real location).

a file kessler cannot read (a typo made by hand, half a file) is put aside as
`config.toml.kaputt` beside it, and kessler starts on the defaults and says so
in the status line. nothing in the old file is lost: fix it and move it back.

```toml
music_dirs = ["/Users/you/Music"]
watch_dirs = true      # read the folders again when the window opens

[ui]
ground = "pc engine"   # the colour scheme; menü → farben sets it

[player]
volume = 70
gapless = true
```

**a first start**: nothing switched on — not the music, the radio or the
podcasts — so the window opens on `alles ist ausgeschaltet` and says how to
switch them on; language as the system's, english where it says none; `公園`,
light or dark as the system is (light where it does not say); muto where the
build has it, else asap at width 85 and its own weight, the single-story g,
the open zero; pictures screened, `blaues rauschen`, four tones, `feinheit`
at 0.6; `was läuft` `kompakt`, the library's figures bottom left, the status
bottom right, shuffle and repeat in the header, the scope in the search
field; of the navigation items `alle alben`, `zuletzt hinzugefügt` (80 tracks, and the window
opens on it) and `kompilationen` over the artists, the podcasts' all, no counts beside the artists;
the albums as headings in the track list with covers of 80 points, their
counts and their bitrate, whole compilations; `nr` (flush left), `jahr`,
`genre`, `bitrate` and `länge` in the track list (`wertung` and `plays` off); as many frames as the screen draws (30 on a raspberry
pi), the scope at 20; no screen saver. a config file that is there keeps
what it says.

nearly everything in the file is set from the menu and written back by the
window; it is only worth opening for the few things that have no row there
(`font_dir`, `font_fallback`). keys an older version wrote and that mean
nothing any more — `theme`, `glyphs`, `[keys]`, `replay_gain` — are read past
and dropped the next time the file is saved.

## keys

vim's keys are always there. **menü → allgemein → tasten → tastatur**
(`[ui] keymap`): `vim` (the default) or `emacs`, which adds emacs's own on
top of them, the control key on a mac too, not command: `ctrl` + `n` `p` a
row down and up, `ctrl` + `f` `b` a column right and left (in the search
field, the cursor), `ctrl` + `v` and `alt` + `v` a page (ten rows) down and
up, `alt` + `<` `>` the top and the foot, `ctrl` + `s` the search, `ctrl` +
`g` as `esc`. the key sheet (`?`) then has them in a group of their own.
`pos1` and `ende`, `bild ab` and `bild auf` work in either.

| key | action |
| --- | --- |
| `space` | play / pause |
| `enter` | play selection — several tracks picked with `shift` + `j` `k`: all of them, from the first |
| `n` / `p` | next / previous track — the one before in the queue. shuffled, back to what played before. more than three seconds in, `p` starts the track again|
| `1` `2` `3` `4` | the library, the radio, the podcasts, the ipod — each on its own key, as far as it is there (the podcasts on `3` and the ipod on `4`)|
| `v` / `shift` + `F10` / the menu key | the right-click menu for the row the keyboard stands on — a track (or the tracks picked), a record, a name, a row of the queue or a list, a list, a station, an episode, a row of the podcasts' queue, a podcast — opened beside that row. in it `↑` `↓` (`k` `j`, `tab`) go along the entries, past those grayed out, and on to the stars at the foot of a track's menu, where `←` `→` (`h` `l`) give one star less or more at once; `enter` does the one stood on (on the stars, closes the menu), `esc` (or the same key) closes it, as it now closes a menu a right-click opened|
| `c` then `1` `2` `3` | switch the music, the radio or the podcasts off, as under menü → allgemein → funktionen (a view switched off while open goes back to the one open before it, where that is still on — the radio after the podcasts opened from it): within a second of `c`, or while `c` is held, for as many digits as are pressed under it. the foot says how to switch it back on — or, for a view off already, that it is (`podcasts sind schon aus — 3 schaltet sie ein`)|
| `0` | every column as wide as the others again, in the library, the radio and the podcasts — as the window opens, and as a double click on a gap does for the two beside it; they slide there rather than jump |
| `1` `2` `3` on a view switched off | switch it on again and open it (the same digit twice within a second)|
| `j` `k` / `↓` `↑` | move down / up (`shift` to select several) |
| `cmd` + `a` | select all: every track, from the tracks or the albums; every row, from the queue. not in the artists, nor in an open list (`ctrl` + `a` on linux) |
| `esc` | select nothing: no track, no row of the queue or a list is marked, the cursor's neither. the next step, click or column marks the cursor's row again. a click beside the rows of the tracks, the queue or a list does the same. while the queue or a list has the keys, the track list keeps its cursor but does not mark it|
| `h` `l` / `←` `→` | previous / next column, past the last one into the side |
| `tab` | on to the next column, the side with them, and round again; `shift` + `tab` back |
| in the side — the log, the lyrics, the information, the other artists, the equalizer, the ipod — and on an episode's or a station's page | `j` `k` / `↓` `↑` go to the next thing that can be clicked, or scroll on three rows where none is near; `page up` / `page down`, `gg` / `G`, `home` / `end` as in a list; `h` `l` / `←` `→` to what stands beside it, at the end of the line on to the next column; `enter` does what a click does; `esc` back to the list. in the equalizer `shift` + `↑` `↓` (`shift` + `k` `j`) raise or lower the band stood on by half a decibel, `enter` sets it flat. a click there takes the keys along, and the next step goes on from it. a column all in sight with nothing to click is passed by. the keys that do something to a row — `a`, `d`, `e`, `v` — leave the lists alone meanwhile; on an episode's page they are the episode's |
| `g` `g` / `shift` + `g` | to the top / the bottom of the column, as in vim |
| `shift` + `p` | to what is playing, from any view: the track in the library or on the ipod, the station, the episode — the keyboard on it, as a click on it in the header does |
| `shift` + `s` | the column the keyboard is in, sorted another way — the next order its head has, as a click on the head: the artists, the albums (a–z, z–a, `zuletzt`, then by year either way), the stations kept, the podcasts; in the tracks through all the heads shown, left to right, each down and then up. where a column has no order to change, the status line says so |
| `shift` + `←` `→` | seek ten seconds |
| `,` / `.` | seek a minute back / on |
| `/` | search (`enter` or `tab` back to the list, `esc` to leave); in the field `←` `→` move the caret, `alt` with them a word, `cmd` with them or home / end to either end|
| on the radio | `j` `k` / `↓` `↑` the station or a row over them, or the line in „gerade gehört"; `h` `l` / `←` `→` / `tab` between the stations, the station's page (on `abspielen` first, `enter` presses it), „gerade gehört" and the side; `enter` plays the station, opens the list, or keeps the line heard (or lets it go), or shows who sang a song kept; `d` / `backspace` forgets a song kept; `u` the songs kept, in the place of `informationen`, and away again; `esc` or `←` a step back out of a list|
| on the podcasts | `j` `k` / `↓` `↑` the next row of the first column — „neueste", „offen", „heruntergeladen", „gemerkt", a podcast — chosen at once, or the next episode looked at, its page beside the list; `h` `l` / `←` `→` / `tab` (`shift` + `tab` back) between the podcasts, the episodes, the episode's page and the queue or what stands in its place; `enter` into the episodes, or plays the episode; `shift` + `↓` `↑` picks a run of episodes, `cmd` + `a` all of the list — picked, the right-click menu does to them all, and the page beside them says what can be done, `→` into it; `a` into the queue or out; `d` / `backspace` archives or brings back; `v` on a podcast in the first column (one followed, or one a search found) its menu, `folgen` or `nicht mehr folgen`; `esc` lets the picked go, then the episode looked at; `gg` / `G` top and foot. in the queue, as in the music's: its played rows, the episode playing and what comes are one list for `j` `k`, arriving there on the one playing — with a cursor of its own, so the episodes and the episode's page stay as they are while it moves; `d` / `backspace` take the row out instead of archiving it, `shift` + `j` `k` carry a row of what comes up or down, `shift` + `d` twice empties it all, `enter` plays (the one playing plays on); `shift` + `↓` `↑` picks a run of rows across played and to come, `cmd` + `a` all of them — `d` takes them all out, `shift` + `j` `k` carries those to come together, `esc` lets them go |
| `a` / `shift` + `a` | queue: at the end / next |
| `d` / `backspace` | in the queue: take the track out |
| `cmd` + `backspace` | the same, as the finder takes things away (`ctrl` + `backspace` on linux) |
| `shift` + `d`, twice | in the queue: empty it, all but what is playing. the first press asks („shift + d again to clear“), the second within two seconds clears, as `q` quits |
| `shift` + `j` `k` | in the queue: move the track (or the picked run) down / up |
| `shift` + `↓` `↑` | in the queue: pick a run of tracks |
| `w` | show the queue — not over the radio nor the ipod, whose columns stand where it would|
| `shift` + `w` | what else can stand in this column: `↓` `↑` (`j` `k`) and `enter`, or a row's own letter, choose; `esc` or the key again goes back |
| `u` | lists instead of the queue |
| `shift` + `u` | open the next list |
| `i` | about the artist |
| `o` | other artists: like yours, not in the library yet; not on the radio or the podcasts |
| `b` | the screen saver, now |
| `y` | the lyrics of the song; not on the podcasts |
| `z` | the equalizer |
| `e` | edit tags |
| `t` | the log |
| `s` / `r` | shuffle / repeat |
| `+` / `−` | volume |
| `shift` + `t` | light ↔ dark |
| `shift` + `f` | next color scheme, light or dark as it is |
| `alt` + `shift` + `f` | previous color scheme |
| `f` | full screen (also `cmd` + `ctrl` + `f` on a mac, `F11` on linux) |
| `cmd` + `+` `−` `0` | everything bigger / smaller / as the system has it |
| `m` | open the menu: every setting |
| `?` | every key at a glance |
| `q` `q` | quit (twice within two seconds) |

menu → allgemein → `tasten` → `alle zeigen` and `?` both lay the list over
the window (from the menu, the menu fades out first and the list fades in,
the veil staying), all of it at once, with no heading and nothing set in;
`?`, `esc` or a click puts it away. only on a screen too short for all of it
does it scroll — the wheel, or the arrows. the sheet has a search: whatever
is typed while it is up goes into the field on its first line, no click
needed. a key answers when every typed word is one of its keys (from two
letters on, the beginning of one, so `shi` finds `shift`) or begins a word
of what it does or of its group, as shown in the window's language. `esc`
empties the field, a second `esc` puts the sheet away; `?` closes it only
while nothing is typed. the keys that do not answer are set back where they
stand, so the sheet keeps its size and shape. `j` `k` no longer scroll the
sheet — they are letters for the field.

in the search, `enter` and `tab` leave the line with the words standing and the
list still filtered, and hand the keys back: `j` `k`, `a` and `enter` then act
on what was found. `enter` used to play the selection straight from the line.

emptying the queue (its head under the pointer) leaves the track
that is playing; it plays on to its end. with nothing playing, all of it goes.
the artist's column follows the queue's cursor while the keyboard is in the
queue.

several rows of the queue can be picked at once: `shift` + click or `shift` +
`↓` `↑` takes a run from the cursor, `cmd` (or `ctrl`) + click one more row.
`d` or `backspace` then takes all of them out, and `shift` + `j` `k` carries a
run as one block. a plain step or click lets them go, and so does the queue
changing from elsewhere.

the menu is set in tabs: the tabs down the left — `allgemein`,
`darstellung`, `seitenspalten`, `musik`, `radio`, `podcasts`,
`ipod`, `daten`, `über`, the keyboard's only while one is plugged in (the ipod's always) — and what the chosen one holds
beside them, the sheet as tall as the tallest tab, so it does not jump from
one to the next. every tab is measured as it opens, so it stands in the
middle of the window from the start; before, it knew only the tabs it had
shown, and grew downwards off center when a taller one was chosen. a window
too narrow for the tabs down the side has them along the top instead, on a
second line where they do not fit on one (before, the sections stood one
under the other) — the open one underlined as in the masthead's switch, all
of them in the regular cut. only what the tab holds scrolls: the tabs stay
where they are, and each keeps its own place in it (before, the next tab
opened as far down as the last had been scrolled). the sheet keeps the
height it opened at: a list folding out under a row — the licenses, the features of the typeface — is scrolled through inside it instead of the sheet growing. a
window resized has it measured afresh.

**answers stand side by side**: a row with a few to choose from shows them all at its right, the one in use underlined and in the ink, and a click takes one. where they do not fit beside the name they go on to further lines, flush right, or stand under the name. what is only on or off says `an` or `aus`, and a click turns it over.

**pages**: a row that ends in `→` opens a page in the tab's place, with a picture of what is set there at its top that changes at once: `farbschema`, `bilder`, `schrift`, `icon` and `suchfeld` under `darstellung`, the `einstellungen` of the `leiste oben` there, and those of the `bildschirmschoner` under `allgemein`. the row says what is chosen there; `bilder` names the raster after the style, `raster, blaues rauschen`. `←` with the page's name, at its top, leads back, as does the open tab's name.

a section's heading that would only repeat the name of its tab is left out,
so the first row stands level with the tab beside it; the headings of
further sections in a tab (`wiedergabe`, `idtags ergänzen`, `über künstler:innen`, `leiste unten`, `last.fm`, the three columns under `musik`) stay. those three say only which column —
`künstler:innen`, `alben`, `titelliste` — the tab says the rest.

`musik`, `radio` and `podcasts` each hold what is that view's alone, as the
switch at the top names them: under `musik` the library (`bibliothek`,
`idtags ergänzen`, `über künstler:innen`), its three columns in the order they stand —
`künstler:innen`, `alben`, `titelliste`. with the music switched off
(`allgemein` → `funktionen`) its columns leave the tab; the library stays, as
the ipod is filled from it. `wiedergabe` and `last.fm` stand under
`allgemein`, as they are not the music's alone. `seitenspalten` holds the side columns, which every view shares.

the sheet has a head: the program's figure at the left — the vectorscope's
figure, still, or moving with the music while something plays — with
`kessler` beside it and under that, at the label's size, its number and the
build's commit (before, the number as large as the name and the commit after
it; a development build says `· dev` after the number, and its window is
called `kessler dev`) — the three a shade more widely spaced than their
sizes elsewhere, 0.4 points a letter — and `schliessen` at the far end, set
like `menü`: a click closes the menu, for whoever does not know the keys.

it is worked from the keyboard like the columns: the tabs are one column and
what the open one holds the other. `h` `l` (or `←` `→`) go from one to the
other — the open tab wears the marker while the keyboard is in the tabs,
which is where each opening starts (before, the first `↓` went to the first
row) — and `j` `k` (or `↓` `↑`, or `tab`) move within: from tab to tab, or a
cursor through every row of the tab that does something, and the sheet
scrolls to keep it in sight. on a slider `h` and `l` move it a step, and on answers side by side they go to the one before or after (from the first, `h` leaves the row); `enter` there takes the next, round again after the last.
`enter`, `space` or `l` do what a click on the row does, and from a tab go
into it. from anywhere, `shift` + `h` `l` (or `←` `→`) and `[` `]` go to the
tab before and after, and a digit to that tab. the page keys go ten rows at
a time, `home` and `end` to the first and the last. on a page `h` or `esc` goes back to the tab, with the cursor on the row it was opened from; otherwise `esc` closes the menu, and `m` always does.

in a field — the tag editor, a list's name, the artist's form — `cmd` + `a`
marks the whole value: the next letter replaces it, `backspace` takes it
away, `cmd` + `c` copies it, `cmd` + `x` cuts it, and an arrow puts the
caret at that end instead. `cmd` + `backspace` empties the field outright.

## supported formats

mp3, aac and apple lossless (both `.m4a`), flac, ogg vorbis, wav and aiff
(`.aif`, `.aiff`, and aiff-c as `.aifc`) — what rodio decodes with the
symphonia codecs built in — and opus (beta: `.opus`, and opus in an `.ogg`
or `.oga`, told apart from vorbis by its head), read by a decoder in pure
rust beside rodio's; seeking, gapless and the loudness measurement work as
for the rest. on the ipod, opus is converted like flac (rodio 0.23 with symphonia's simd paths; no
recording, no dithering of the output). before that an `.m4a` from itunes'
lossless import said „unrecognized format". aiff-c (garageband, logic and
macos write it, often little-endian `sowt`) plays uncompressed, as 32- or
64-bit float, a-law and µ-law; only ima4-compressed aiff-c, from old mac
sound files, does not. the format column says `aiff` for both, and sync
converts an `.aifc` for the ipod like a flac (the firmware is only sure to
take plain aiff). not yet: wavpack, monkey's audio, musepack, dsd and
wma — a scan counts them per format, so the next one worth the work is
known.

a file that cannot be played is never put in the queue by a double-click,
and choosing one — a row of the queue, the next track — while something
plays leaves the queue and the header on what is heard; the status line
says why.
`SUPPORTED_EXTENSIONS` in `src/library/metadata.rs` is deliberately narrow:
listing a format there that playback cannot handle only imports files that
fail later.

## ipod

**reading** works on any ipod with a little-endian database: every track with
its metadata, rating, play count and file path, plus all playlists in their
stored order.

**writing** depends on the model. the ipod classic (2007 to 2009) and the
nano 3g and 4g expect the database to carry a signature (hash58, an
hmac-sha1 keyed to the device's firewire guid); without it they show an
*empty library* even though every file is still on the disk. kessler signs
for them — in beta: tried on few devices yet, and the model in the device
column says `(beta)`. the guid comes from `SysInfoExtended`, else from the
`FirewireGuid` line of `SysInfo`, else from the usb serial number, which on
these ipods is the same sixteen digits; where none of the three has it,
nothing is written. the database for them gets the longer header itunes 7.4
wrote and a version no older than that one's. every other ipod gets its
database exactly as before, unsigned. later schemes (the nano 5g and after)
are not written. `kessler ipod sync` identifies the hardware first and
refuses rather than breaking it; `kessler ipod info` prints the verdict, and
the ipod report says where the guid came from.

the master playlist carries the library's indices as itunes
writes them (`mhod` 52 for title, artist, album, genre and composer, without
jump tables, as apple writes them), and lists the tracks in the artist index's
order. a 3g builds its artists, albums and genres menus from them; without
them it walks the tracks in the order they were added and folds only
neighbors together, so an artist synced in several goes stands in the menu
several times, with every record under each. names go onto the device
trimmed, each run of spaces one space, invisible characters left out. a
device whose database is not yet in that order is written again by the next
sync even with nothing to copy (`menüs: neu ordnen`).

the artist column (library, ipod, lists) and the track list
sorted by artist run in the same order as the ipod's own menus, the one
apple's software writes into the indices: what stands before the first letter
or digit does not count („(((Microwaves)))" under m), accents fold („ÄÄNIPÄÄ"
among the a), names beginning with a digit after the letters (as apple has
them), numbers by their size (6955 before 40318), and
a nameless artist last (`db::shelf_key`).

the tracks are numbered afresh whenever their numbers would not
rise down the track list. a 3g finds a track by its number as if they rose, as
they do in every database itunes writes; with the list in the artists' order a
track copied over later would carry a higher number than those after it, and
the 3g's artists menu would stop at the first such track. a database whose numbers do
not rise is written again by the next sync, and the report says `track numbers
rise: yes/no`. every text in the database carries the word
apple and libgpod set to 1 beside its length, and a copied track names its
kind (`mhod` 6, „MPEG audio file" and the like), as itunes does.

a device with an `iPod_Control` folder but no database yet — one
just restored in the finder, say — counts as an ipod: it reads as an empty
library, and the first sync makes the folders and the database, as libgpod's
`itdb_init_ipod` does. to fill an ipod anew from nothing: restore it in the
finder, then sync it with kessler. the report says `none yet` under
`database`.

every track goes on ticked (0 at its entry's `checked` byte, as itunes writes
it; an older ipod passes over an unticked track when it plays a record on) and
marked as audio. a database with unticked tracks is written again by the
next sync. each copy first asks the device whether it still has room, so
converted files, whose size is not known before, cannot fill it. a sync
leaves a backup of the database beside it (`iTunesDB.kessler-backup.<time>`);
only the newest 10 stay. `beim anschliessen: abgleichen` does nothing when
there is nothing to do. the database's header keeps what itunes wrote into
it — its language and the library's own number — and where nothing did,
kessler writes the window's language and a number of its own, which stay
from then on. the ipod's own settings (`iPod_Control/Device/Preferences`:
backlight, clicker, equalizer, language) are never touched.

| model | sync |
| --- | --- |
| ipod 1g–4g, photo, 5g/5.5g video, mini, nano 1–2 | works |
| ipod shuffle 1g–4g | works, with its `iTunesSD`, no voiceover |
| ipod classic (6g/7g), nano 3g–4g | works, signed — beta |
| nano 5g+, touch, iphone | refused — different format entirely |
| unrecognized model | refused, on purpose |

a shuffle has no screen and never reads the `iTunesDB`: it plays what
`iPod_Control/iTunes/iTunesSD` lists. every write of the database on a shuffle writes the `iTunesSD` from it
too — the plain one of the first and second generation, the chunked one with
playlists of the third and fourth — and clears the shuffle's `iTunesPState`,
`iTunesShuffle` and `iTunesStats`, which point into the old one by position.
the order it plays in without shuffling is album artist, album, disc,
number. voiceover is left out: the third and fourth generation play as with
voiceover turned off. not yet tried on a real shuffle.

a shuffle is known by the model number in `iPod_Control/Device/SysInfo`,
the fourth's later colors (2012 to 2015) included. when that
number is missing or unknown, kessler looks for the `iTunesSD` only a
shuffle has: one beginning `bdhs` is taken for a fourth, one of a short head
and 558 bytes a track for a second (each pair writes the same list, so
only the picture can be wrong). a device kessler does not recognize says
„modell … unbekannt" in its column.

**how a model is known**, as libgpod knows it: the model number in
`iPod_Control/Device/SysInfo`; where that is missing, the last three
characters of the serial number (from `SysInfo` or `SysInfoExtended`), which
name the model as surely; for a shuffle, its `iTunesSD`; and, where none of
that says it — `SysInfo` missing, or written by another program without a
model number in it — the number the ipod gives on usb (apple's `05ac` and
one product number a generation, `1201` the third, as the public list of usb
numbers names them — on linux from `/sys`, on a mac from `diskutil` and
`ioreg`, behind any number of hubs; nothing over firewire): known so, the
model number is written into `SysInfo` (its other lines kept), as itunes
would, and the ipod is known from then on — unless a model number kessler
does not know stands there already, which stays. the ipod report (⌥ → `bericht speichern`) lists the files in
`iPod_Control/Device` and how the usb number was looked for, step by step. a restore or a fresh
format — an ipod given a memory card instead of its disk, say — takes
`SysInfo` away, and where the usb number does not say it either, nothing is
known: the column offers **`modell
wählen…`**, the list of models, and the one chosen is written back to
`SysInfo` (one model number of that generation, as gtkpod does), so the ipod
is known from then on, to other programs too.

**what makes kessler sign**, whatever model it is taken for: an ipod that
says itself, in `SysInfoExtended`'s `DBVersion` (3), that it wants a signed
database, and one whose database on it already carries a signature (the
hash58 in its header) — then a model chosen wrongly by hand cannot make
kessler write an unsigned one, which such an ipod shows as an empty library.
a `DBVersion` past 3, or a later hashing scheme named in the database, keeps
kessler from writing at all. the reason stands under `schreiben: nein` in the
menu.

the third generation turns in the device column as itself too: narrower
than the player, its screen at the top, under it the row of four round touch
buttons, and the touch wheel below — after its own measurements, with
finer rings round its buttons and wheel than the other players have.

a shuffle is treated plainly. in the device column it turns as itself
rather than as the player with a screen — the white stick of the first,
the square clip of the second, the bare stick of the third, the small
square of the fourth, no cover on any. a sync copies and removes music and
leaves tags and sound check on the device as they are, since nothing on a
shuffle shows them; the first and second have no playlists, so they get no
„zuletzt hinzugefügt" and their column says nothing of lists.

the last row matters: an unknown ipod is treated as one that *might* need a
signature. refusing is recoverable; writing an unsigned database to a device
that wanted one is not.

### the ipod in the window

plug one in and its name appears in the header, next to the menu — nothing
else moves; the window stays on the library. click the name and the window
reads the device instead: the same three columns, the same search, the same
rows — read from the device's own database rather than from sql — with the
device's panel in the fourth column, in the window's own colors. `1` `2`
`3` `4` choose the words of the switch at the top — `musik`, `radio` when it
is on, `podcasts` when they are on, `ipod` while one is plugged in — each
always on its own key (the keys counted along the words there were, and the
podcasts stood last). click the name again, or `schliessen` in the panel,
and it is the library again. the device's panel is only ever there with the
device's shelf: library and device are kept strictly apart, so the device's
line in the foot goes over to the device too, and so does anything sent to
it from the library.

everything you would otherwise do in a terminal is in the window too:

- **menü → ipod** — which device it is, which generation and model number, how
  full it is, how many tracks and playlists it carries. on a model that cannot
  be written to, one row says so instead of offering to. with nothing plugged
  in, the tab is there all the same: it says `nicht angeschlossen`, and what
  is set there holds for the next ipod the moment it is plugged in.
- **`beim anschliessen`** (`ipod_on_connect`) — what happens when an ipod is
  plugged in, or is already when the window opens: `nichts` (the default),
  `fragen` — the overview `überspielen: ganze bibliothek…` opens, to be
  answered — or `abgleichen`, that sync straight away, without asking,
  converting as `flac umwandeln` says. never on a model that cannot be written
  to, and never over a transfer already under way.
- **`gespielt & bewertet`** (`ipod_take_plays`, on; only counts and ratings,
  never files; says `in bibliothek und last.fm`, or `in die bibliothek`
  without last.fm, or `aus`) — what the ipod played and rated while it was
  away comes in when it is plugged in, before anything else happens: the plays
  are added to the library's counts (and its history, spaced a track's length
  apart, the last at the time the ipod noted), a rating set on the ipod
  becomes the library's, and with last.fm connected each play is scrobbled at
  the time it was heard — those older than two weeks only into the library,
  since last.fm files nothing older. the ipod counts in a file of its own
  beside its database, `iPod_Control/iTunes/Play Counts`; kessler only reads
  it on plugging in, and remembers in `ipod-plays.toml` beside the library
  what it has taken, so a second plug-in before the next sync takes only what
  is new. the log says how many plays came in, how many went to last.fm and
  how many belonged to tracks the library does not have. whenever kessler
  writes the ipod's database — a sync, a removal — it folds the file's counts
  into it first and takes the file away after.
- **`überspielen: ganze bibliothek…`** — the same as `kessler ipod sync
  --apply`, by way of a panel that says what it *would* copy: how many tracks,
  how many megabytes, what is already there, how much room would be left.
  nothing is written until that panel is answered.
- **`datenbank: sichern`** — `kessler ipod backup`. a sync makes a backup by
  itself before it writes; this is for making one when you are not about to.
- **`auswerfen`** — the same word the device's own footer carries.

a selection goes over without the menu: right-click tracks or a record →
`auf den ipod`, which goes over to the device and opens the same panel there
for that selection. or drag them — tracks, a record by its cover or name —
to `ipod` in the header, as the music app takes them on the device in its
sidebar: while tracks are carried the word opens into a place to put them
down that says `hierher ziehen zum hinzufügen` (as wide as the words need),
pushing what stands left of it aside, and darkens with them over it; letting
go goes over to the device with the panel. not while a copy or a removal is
under way, and not to a device kessler does not write. a plan still waiting
for its yes in the ipod's column, or the result of the last sync, does not
stand in the way (a removal waiting for its yes neither): the dropped tracks
replace it with a plan of their own. when `ipod` stays shut, the status line
says why as soon as the tracks are picked up.

while an ipod is plugged in, the library's track list marks what is on it
already: the word „ipod" beside the title, a label like „flac", where that is
one too after it. what counts as on it is what a sync would leave be, found
the same way. menu → ipod → `markierung in der bibliothek` (`[ui]
device_mark`) chooses the mark: `wort „ipod“`
(the default), `punkt` (a small dot instead) or `aus`. the device's own shelf
carries no mark — everything on it is on it. so a library bigger than the ipod
goes over a piece at a time: right-click what is not marked → `auf den ipod…`.

**taking tracks off.** on the ipod's own shelf, right-click tracks, a
record or an artist → `vom ipod entfernen…`. the device's column asks first — what goes,
how much room it gives back — and only `entfernen` does it: the database is
backed up, written without those tracks (and without them in every
playlist), and then their files are deleted. the library is not touched.

the panel — the plan, then the copy under way, then what came of it — stands
in the device's own column, under what the device says about itself, so the
records and their tracks stay where they are. while the copy runs, the space
line and its bar follow it, read twice a second.

### formats

no ipod of any generation plays flac or ogg vorbis. copying one across is a
*silent* failure — the file transfers, takes up space, and the device simply
never lists it. so sync checks each track against what the identified hardware
can actually decode and sets the rest aside:

| generation | plays |
| --- | --- |
| ipod 1g–2g | mp3, wav, aiff |
| ipod 3g | the above plus aac/m4a |
| ipod shuffle | mp3, aac/m4a, wav — aiff is converted |
| 4g and later | the above plus apple lossless |

**on a mac nothing has to be installed to convert.** macos brings its own
converter, `afconvert` (core audio): it reads flac, wav, aiff, aiff-c and apple
lossless and writes aac and apple lossless. what it becomes is **menu → ipod
→ `umwandeln in`** (`ipod_format`): `aac 192`, `aac 256` (the default) or `aac 320` — at 44.1 khz, in the encoder's best quality — `alac, verlustfrei`
(apple lossless, 16 bit, 44.1 khz, about three times the size; only for an
ipod that plays it — the others get aac 256) or `mp3 320`. kessler then
writes the library's tags into the new file. what core audio cannot read —
ogg vorbis — mp3, and devices older than the third generation, which have no
aac (they get mp3 whatever is chosen), need **ffmpeg** (`brew install ffmpeg`,
found on `PATH` or where homebrew and macports put it); on linux and windows
ffmpeg does all of it, aac and apple lossless too. originals are never
touched — each conversion is made in a folder `kessler-transcode-…` in the
system's temporary folder, deleted as soon as it is on the ipod, the folder
when the sync ends; one left behind by a sync that never ended (the program
quit in the middle) is cleared at the next start.

what is already on the ipod stays as it was converted: a sync knows a track
by its library id or by its artist, album, title and length, never by its
format, so nothing goes over twice. to bring the copies into the form now
chosen, the device's column offers **`neu umwandeln`** — with how many
tracks, there only while some are in another form (aac at another rate, aac
where apple lossless is chosen, and so on): it converts them again, puts the
new copies on, and takes the old ones off once the new database is written.
the plan to say yes to comes first, as for a sync.

while a sync runs, `abbrechen` under it stops it after the track being
copied, and the database is written for what is across: nothing copied lies
on the device unlisted, and the rest goes over with the next sync.

in the window it is **menu → ipod → `flac umwandeln`** (`ipod_convert`, on
by default): with it on, `überspielen` converts on the way and the plan says
so before anything is copied — `umwandeln: 123 titel — flac → aac`. off, the
plan offers `überspielen` and `mit umwandeln` side by side. the device's
column says `wird umgewandelt` instead of `spielt es nicht` while it is on.
`kessler ipod sync --transcode` does the same from a terminal.

**podcasts on an old ipod** — an experiment: **menu → ipod →
`podcasts als playlist (experiment)`** (`ipod_podcasts`, off by default; the
row is there while the podcasts are switched on). the old ipods have no
podcasts of their own, but they have playlists. with it on, `überspielen:
ganze bibliothek` also takes the episodes that are fetched and not heard yet
— the ones under `heruntergeladen`, without the heard and the archived, the kept ones
always — and writes a playlist `podcasts` of them, the newest first. on the
device an episode is a track like any other: its title, its podcast as artist
and record, the genre `podcast`. what the device cannot play is converted as
the music is. an episode heard or archived since goes from the device again
at the next such sync, its file with it, and the plan says so (`… gehörte
folgen kommen weg`) — only the episodes kessler put there itself; this is
the one thing a sync deletes. not on a shuffle, which has no playlists, and
where an episode was left on the device does not come back to kessler.

a converted file is deleted as soon as it is on the device. the new database
is written out to the disk in full before it takes the old one's place, and a
track whose folder cannot be made counts as failed by itself — the sync goes
on and writes the database for what did arrive.

note what this does to matching. a flac in the library and its mp3 on the ipod
have nothing in common size-wise, so sync compares artist, album, title and
**duration**, rounded to whole seconds. matching on file size would re-copy
every converted track on every sync, forever.

### what sync does

it is **additive** for music. tracks already on the ipod stay there whether
or not the library still has them, and a sync never deletes a file on the
device — that would mean removing files a user may have no other copy of.
taking tracks off is a thing of its own, asked for by hand (above). `kessler ipod
sync` without `--apply` only prints the plan.

**playlists are the library's.** in the window, `synchronisieren…` (the whole
library) takes every playlist off the device but its library list and
`zuletzt hinzugefügt`; the plan names each one before anything is written,
and the column says `alte playlists: n · kommen weg`. the music in them stays.
podcast lists are left alone.

**tags follow the library.** a track already on the device whose tags have
changed in kessler — title, artist, album, album artist, genre, year, track
and disc number — gets the new ones in the device's database; the file is not
copied again. a field the library leaves empty takes nothing off the device.
the column says `idtags: n geändert`, the plan `n titel neu getaggt`.

**sound check comes along.** where kessler knows how loud a track is (see
*leveling*), it writes the ipod's sound check figure for it — with a copy,
and for tracks already there as an update of the database, like tags. turn
sound check on in the ipod's own settings and it levels the same way.
the column says `sound check: n neu`.

matching goes three ways, in order. a track kessler copied carries the
library's id in its persistent id (`KESS` and the id), and is found by it
whatever its tags say now; copies by older versions are re-stamped when they
are found. then artist, album, title and length in whole seconds — not paths,
which differ on each side, and not file size, which a conversion changes.
last, for a track whose tags changed before it carried the id: the same
length, and artist and album with a nearly-same title, or the same title with
artist or album — taken only when exactly one track on the device fits and
nothing else has claimed it. the worst case is a duplicate, not a lost track.

the order of operations is chosen so an interrupted sync cannot break the
device: the old database is copied aside first, then files are copied, then the
new database is written to a temporary file and renamed into place. kessler
also parses its own output before installing it — a database it cannot read
back is one the ipod would not like either. pull the cable halfway through and
the ipod still has its old, working database and a few unreferenced files.

two database shapes are recognized but not supported, and say so rather than
producing garbage: zlib-compressed databases (newer ipods and ios devices) and
byte-reversed big-endian ones.

the format is implemented from libgpod's `itdb_itunesdb.c`. it is worth noting
that several widely-copied web tables of this format are wrong in two places —
timestamps count from **1904**, not 1970, and string payloads carry an encoding
marker with utf-16le text rather than being plain utf-8. `src/ipod/itunesdb/`
follows the reference implementation instead.

tests build a synthetic itunesdb byte by byte (`test_writer.rs`) and parse it
back, which pins down every offset without needing a device attached. the
writer is then checked against *that* fixture rather than only against its own
output — reading a database this code did not write, writing it out and reading
it again would not survive a misunderstanding shared by reader and writer.

## layout

```
src/
  main.rs        cli entry point (clap): the window, and scan/stats/paths/
                 lastfm/ipod subcommands
  config.rs      toml config, xdg-ish paths
  error.rs       KesslerError
  db/            sqlite schema, queries, models
  library/       scanner (walkdir), metadata and tags (lofty), covers, years
  player/        rodio audio engine, play queue, shuffle/repeat
  lastfm/        scrobbling
  media/         the system's media keys and now-playing (macos; linux by mpris)
  ipod/          device detection, model table, itunesdb reader/writer, sync
  gui/           window frontend (egui)
    mod.rs       the window's state (GuiApp) and its frame loop
    app/         what the window does, one `impl GuiApp` per subject
    library.rs   drawing: the columns, the masthead, the fourth column,
    library/       the forms and the right-click menu
    menu.rs      the menu sheet
    theme.rs     design tokens; text.rs, every piece of text
```

`gui/` sits behind the `gui` cargo feature, on by default; without it the
program is its subcommands. `db`, `library`, `player` and `ipod` know nothing
about the window.

the ipod code sits behind the `ipod` cargo feature, on by default;
`cargo build --no-default-features` leaves it out entirely.

## the window

`kessler gui` opens the same library in a window, with the mouse working:
click a row to select it, double-click a track to play it (at the end of the
queue — see below), drag along the
progress rule to scrub through a track.

it is built to one deliberately narrow set of rules, which live in
`src/gui/theme.rs`:

- **two type sizes.** 15px for content, 11px for labels. there is no third,
  and a test fails if one appears.
- **two weights**, regular and bold.
- **one sign for the pointer**: whatever does something gets the light plate
  under it, eight points round the ink of its words. the arrows to the
  neighboring columns keep their own tone. the status line, the device line
  and `auswerfen` turn to the ink, as `menü` does (news keeps the accent).
- **the status line** sets who speaks a little apart from what they say:
  `last.fm zählt in 0:30`, `ipod 14 titel`.
- **three tonal values** plus one accent, and the accent says one of two
  things only: this is what plays, or this is news — a status, an error, a
  scan under way.
- **lowercase throughout**, after the hfg ulm — which set its own name that
  way. the practical gain in a list of thousands of rows is that without
  capitals the line is quieter and word shapes stay easier to tell apart.
  the one exception is the tag editor, which shows what will be written into
  the file, capitals and all.
- **no lines.** columns stand apart by whitespace. a plate says where the
  hand is: a light one under the pointer, the same tone a little stronger
  under the keyboard's row and the one just clicked, its name regular. weight says what is chosen where
  the hand is not: the artist whose albums are showing, the album whose
  tracks are, in bold and without a plate (before, those wore a fainter
  marker and stayed regular, and the keyboard's row was bold). a chosen or
  playing name stays bold under either plate too — the pointer's the
  keyboard's; before, it went regular, and in a face whose weights are not
  one width — muto — it grew and shrank as the hand passed. the menu's tabs
  follow the same three states. the one rule in the whole interface is the
  two-pixel progress bar, which turns out always to be carrying something:
  how far into a track you are, or that there is no track.

because size is off the table as a device, hierarchy comes from four axes and
each does exactly one job: weight says what is selected, tone says what
recedes, letter spacing says what is a label rather than content, and the
plates say where the hand is. weight applies to names only — the
artist, the album, the title. a track number set in bold does not make its row
easier to find; it only makes the column of figures look uneven.

what is playing wears the accent in all three columns at once — its artist,
its record and its title — so the three read as one line across the window,
and, with `pfeile` on, the playing track has a `→` before its title, after the number. a hovered name is a
gray plate and nothing more, so the two can no longer be mistaken for each
other.

the window gives ground as it shrinks, and it gives it in a fixed order: the
leading between rows tightens as the window loses height, and the two name
columns give up width before the track list does, because the track list is the
one column whose content has no natural length. the two type sizes never move.

lists fade out at the top and bottom rather than ending at a cut edge — but
only once there is something scrolled past, so an unscrolled list never has
a washed-out first row. the fade reaches 28 points in, as does the air under
a list's last row. the fade is all there after a few points scrolled. moving
the selection scrolls the column with it, keeping three rows of daylight
above and below, so it never walks off the edge. while the pointer is over a
column, a thin mark just outside its right edge — five and a half points
out, half way between a marked row's plate and the divider — says how long
the list is and where in it you are. it can be taken hold of the way a mac's
own scroller can: pull it to scroll, or press beside it to jump there. the
line that appears in the gap between two columns — pull it to change their
widths, click it to share the row out evenly — is the same thickness and the
same rounded shape.

`/` opens a filter line under the masthead — click the `/ suchen` line to do
the same. it narrows all three columns at once and says how much is left.
words are anded, so `eno green` finds *another green world* and nothing
else, and accents are optional on both sides: `bjork` finds björk and so
does `björk`. so are signs — `acdc` finds ac/dc, `dont` finds *don't* — and
*and*, *und*, *the* and *&*. where nothing at all is found, a slip is
forgiven: `childen of bodom` finds children of bodom (one letter in words of
five, two from eight on, never in a number). `Esc` clears it. `←` `→` move the caret through what is typed,
`alt` with them a word at a time, `cmd` with them (or home and end) to
either end; a letter goes in, `backspace` and `delete` come out, at the
caret — with `alt` a word at a time, `cmd`+`backspace` everything before the
caret, and the letter under the block stays legible in it. `↑` `↓` still
move through the list.

the column heads are the sort control. click one to sort by it, click it again
to turn it round. every head stands in the same tone, the one holding the
order too — its arrow says so — and under the pointer wears the light plate
the words in the header do. by keyboard `shift` + `s` goes through the orders of
the column it is in. `vol` in the top line has a rule to drag beside
it; scrolling with the pointer on it turns it too, up or right for louder
(a notch of a wheel is two points), its figure showing for a moment.

both rules — the timeline and `vol` — **swell** under the pointer instead of
switching states: over about an eighth of a second the line thickens from
two points to four and the knob grows out of it. at rest the knob is still
there and is exactly as thick as the line, which is the same thing as being
the line, so nothing appears out of nowhere and nothing pops. it sinks back
the same way when the pointer leaves. their ends are rounded, the knob a
disc — in muto (and muto mono) square, as is the mark beside a scrolled
list: the face's own ends are square; the knob there an upright bar as four
points wide and twelve tall. the bar keeps its width all the way and only
grows in height, from the line's thickness, so it slides out of the rule
above and below rather than growing out of a point. square, their corners —
the rules', their fill's, the bar's and the scrolled list's mark — are broken
by half a point: not rounded, only less hard.

a quick flick on a trackpad coasts a quarter of a second rather than half,
so a list thrown against its end springs back less far — the bounce came
with egui 0.37. pushed past its end with a trackpad or a touch mouse, only a
seventh of the push gets through, so a list gives a little and springs back,
eased, as the system's own lists do.

a title too long for its column scrolls sideways while it is selected or under
the pointer — one at a time in a column: the one under the pointer, else the
topmost selected one, so picking a whole album does not set every title
moving — waits a moment first so that sweeping down a list does not set
every row in motion, and slides back when you leave. either way it fades into
the row's own background rather than ending on a cut-off letter. so do a
record's lines beside its cover in the combined view,
while the pointer is on the heading. the line
saying what is playing behaves the same way; there, title, artist and album are
laid out as a single line that happens to change color, so a long one scrolls
as a whole instead of as three pieces sliding apart.

**menü → darstellung → leiste oben → einstellungen → tasten** (`[ui] key_look`) says what
the transport keys carry (in german the words are `start` and `pause`): `worte` (the default: `play` or `pause` written
out, the arrows for a track back and on), `dreiecke` (the words for play and
pause, muto's signs for a track back and on, their plates as under `zeichen`)
or `zeichen`, as on the iphone (unreleased) — every key carries one of muto's own signs:
back, play or pause, on, shuffle, repeat and repeat once. the signs always
come out of muto, whatever face the window is set in, and in the cut of the
words on the keys, so they stand as heavy as `start`; where muto is not
there, both keep to the words. the plates of back and on are as much wider
than the sign as they are taller, play a little further from the two; the
play key then as narrow as the others. under `zeichen` and `dreiecke` an
episode's skips are muto's rings, an arrow round the seconds, back or on, at
the same size as the other signs, 18 points. beside the words of `worte` the
arrows, shuffle and repeat are set at 12.5, a step above the words, so their
strokes are no heavier than the letters'; over the queue they are as large as
in the line along the top. under
`worte` an episode's skips are figures, `−15` and `+30`, with the true minus, the sign set
on the figures' middle as a face's case-sensitive forms set it. shuffle,
repeat and repeat once always stand in the heavier of muto's two drawings,
whose stroke is the arrows' and the words'; that they are on is said by the
accent. in the few schemes whose accent is nearly the middle tone, they stand
in the third tone while they are off, so on and off are told apart.

**menü → darstellung → leiste oben → einstellungen → anordnung** (`[ui] key_order`) says where
the transport keys stand: `kessler` (the default: back, play, on, then repeat
and shuffle a little further off) or `wie ios`, the order kessler on the
iphone (unreleased) sets them in — repeat, back, play, on, shuffle, one row with the same
air from sign to sign all along it. it goes with any of the three looks above; with
`zeichen` the row looks as it does on the iphone. while an episode or a
station plays, the header holds only back, play and on, and both orders are
the same — as they are with `wiederholen, mischen: über der warteschlange`,
where the row is not there.

**menü → darstellung → leiste oben → einstellungen → fensterknöpfe** (`[ui] window_buttons`,
mac only): the window's three buttons as plain circles in the scheme's own
colors, where the mac's stand — `einfarbig` (the default), all three in the
third tone, coming up to the accent under the pointer, or `drei farben`, the
accent, the heads' color and the second tone in the order of the mac's red,
yellow and green — or as the mac draws them (`system`). under the pointer
they fade into their color and show ×, − and +, in the window's own
typeface where it has them; in a window in the back they step back to the
third tone.
the first puts the window away as the mac's red button does, the second
lays it in the dock, the third makes it full screen (with `alt`, as big as
the screen). holding the green button for the mac's menu of tiling the
window is the one thing they do not do; in full screen the mac's own are
there.

on a mac the window's three buttons stand in from the corner, where a mac
puts them in a window with a toolbar, in a band 56 points tall. kessler sets
them there itself, every frame, with no toolbar: a toolbar would take every
click in its band, and the masthead's first line stands in it — the search
field, flatter (22 points rather than 28) and starting clear of the buttons,
on their middle, and the rest of the line — in every view but `kompakt`,
which keeps its line under the band and sends only `menü` up into its
right-hand corner. a narrow window has its line under the band too. the
band's empty parts move the window, and only they: the mac itself would move
it from anywhere in the band, the timeline and the volume included, so
kessler's view tells it not to. a double click there makes it as big as the
screen and back, at once: the window is the size of the screen in the next
frame, and nothing is stretched. the mac's own zoom holds kessler still
while it runs, so the window's last picture is stretched to the growing
frame and everything jumps back to its size at the end.

on a mac, menu → darstellung → `symbol in der menüleiste` (a section of its
own, with the line `oben rechts in der mac-menüleiste` under it, so it is not
taken for kessler's own `leiste oben` or `leiste unten`) puts kessler in the
menu bar. the symbol is the app's icon made small: a rounded
box 16 points square with the k (the ケ in japanese) cut out of it — a square
as the icon is one, its corners rounded by 3½ points. `anzeige` (`[ui]
menubar`) is `an` or `aus`: `aus` (`aus`) puts nothing there and costs
nothing; `an` (`k`) shows the box with its k, playing or not. the picture is
made once and only again for another language, so it costs nothing while
music plays. the symbol is a template
image, so the menu bar colors it like its other ones. a plain click on it
plays or pauses; a right click, or a click with
ctrl, opens a menu 220 points wide: what is playing — its title, artist and
record a line each, wrapped to that width — then ←, `play` or `pause` and → as keys in one row, which keep the
menu open, under them `vol` and a slider (beside the keys in the same row),
which sets the volume as the rule in the header does; while an episode
plays, under them the sleep timer as a key of its own, saying what it says
in the episode's column — `einschlafen: aus`, `einschlafen in 12 min` —
each click a step on, the menu staying open (on linux a line of the panel's
menu); then `kessler zeigen`
and `kessler beenden`, lines between the three parts. each key shows a quiet plate
under the pointer, close around its word. above
the title stands the cover of what plays — a station's picture for a
station, an episode's own picture where it has one, else its podcast's,
which the system's own now-playing shows too — as `cover im menü` (`[ui]
menubar_cover`) says: `neben dem titel` (the default, beside the lines,
which wrap beside it, as tall as three of them), `über
dem titel` (as wide as the menu's text, above the lines, as far from the
menu's top as from its sides) or `aus`.
`gerastert` under it (`[ui] menubar_cover_screened`, on by default) screens
it as every picture in the window is — the method, tones and fineness of
darstellung → bilder, in the scheme's field, ink and second tone — or, off,
shows the cover itself. it is made on a thread of its own whenever the
track, the setting or the scheme changes, and written into the menu while it
is open.

on a macbook with a touch bar, the same section has `touch bar` under it,
and only there: `was spielt` (`[ui] touchbar`, on by default) fills the
strip while kessler's window is in front — the system gives it back to its
own controls, and to whichever app is in front, otherwise. on the left the
cover of what plays — a station's picture, an episode's — 30 points square,
and beside it title · artist on one line (a station's name and what it says
it plays, an episode and its podcast), cut short at the end where it is long
(at most 180 points), small as the window writes them unless
`groß-/kleinschreibung` is on; `kessler` while nothing is loaded. a little way on,
200 points wide and 30 tall, a picture in light gray dots on the bar's black, as `bild`
(`[ui] touchbar_view`) says: `wie im suchfeld` (the default: whichever
leiste oben → `suchfeld` shows, nothing while it shows nothing), any of the
field's pictures by name — `vektorskop` … `kessler saga`, `zeiger` — whatever
the field shows, or `aus`. each is drawn in cells as big as in the field and
screened the same way, on memory of its own; the needles in cells of a
point. it goes while nothing sounds. on the right ←, play or pause (whichever
a press does) and →, which do what the keys in the header do; a station has
no ←. where the bar is too full the picture goes first, then the title, never
the cover or the keys. `ganze leiste` (`[ui] touchbar_whole`, off; only while
there is a picture) puts the picture beside the cover instead, 600 points
wide, with no title and no keys: a touch on it plays or pauses.
the system's own controls (escape, the control strip) stay where they are; an
app cannot hide them, but system settings → keyboard → touch bar settings can
(the control strip off), which leaves kessler nearly the whole bar.

on linux the same symbol stands in the panel's tray, under menu →
darstellung → `symbol in der systemleiste` (with the line `im panel deines
desktops, bei den anderen symbolen` under it): as a status notifier item over d-bus, which
kde, xfce, cinnamon, lxqt and waybar draw themselves, and gnome with the
appindicator extension (ubuntu brings it). the same `an` and `aus`. a panel
has no template images, so `zeichenfarbe` (`[ui] menubar_ink`) chooses the
symbol's color: `wie das system` (light while the system is dark, and when
it says nothing), `hell` or `dunkel`. a plain click plays or pauses, the
middle button brings the window to the front, and a right click opens the
panel's own menu: what plays, `play` or `pause`, `← voriger titel`, `→
nächster titel`, the volume (`vol 70`) with `+ lauter` and `− leiser` under
it, ten at a time (a panel's menu has no sliders), `kessler zeigen` (the
window to the front) and `beenden`.

a window too narrow for the columns side by side — under 640 points, more
with the queue open — shows one column at a time across its whole width, as
an ipod does, and slides to the next. under it a line names the columns on
either side, `← künstler:innen` at the left and `titel →` at the right, a
row above the words at the foot; a click goes there, as `h` and `l` do — into the fourth column too, whatever
it holds. a column opened — the queue, the lists, the information, the words,
the equalizer, the log — is gone to at once, in the music as on the radio and in
the podcasts, and closed again the window slides back to the column it was
opened from; opened from the fourth, it only exchanges what that holds. the
header is the search field and `menü`
alone; under it what is playing, at label size and on three lines — title,
artist, album — then the timeline with its time at the left and the
transport keys at its right. what the status line says stands in the bottom
right-hand corner and what the library holds at the left, as on the compact
line. on a mac `menü` stands in the band's right-hand corner, so the search
field has its line to itself. with nothing beside it the field runs all the
way to the right edge, where `menü` and the keys end.

menu → darstellung → leiste oben → einstellungen → `was läuft` chooses between the two places what is playing can stand:

- `kompakt` — the switch (musik, radio, podcasts, ipod) and `menü` on a line
  of their own at the top right — in a mac's band, beside the window's
  buttons, and on linux in the same place, though there is no band — and
  everything else on one line under them: the search field at its left end,
  narrow until the pointer or the keyboard comes to it, when it opens to
  three quarters of four fifths of the way to 129 points past the width of
  the controls at the right — for typing as far as under the pointer —
  easing in and out over 0.6 s for the whole way, and under the pointer only
  once it has rested there a tenth of a second — and the names and the rule
  move along to make room; then the names at label size (while a station
  plays they take what the long rule would), the time and its rule, the
  transport keys, `vol`, the view and `menü`. with `rand unten` on, every
  column ends above the foot's band, the band the same height whatever
  stands in it; with it off, a column runs down to the window's edge and
  slides back up while what the status line says stands under it. a list scrolled to its end keeps only its own air
  under the last row, wherever its column ends, and its end slides with the
  column. what the status line says goes
  down to the bottom right-hand corner, in short (`last.fm zählt in 0:39` — the
  time until the track counts for last.fm, said for the first five seconds of
  a track and then faded, and `last.fm gezählt` for five seconds once it
  counted; gone while paused — `ipod 14
  titel · 4.8 gb frei`, `auswerfen`), in a band of its own, its baseline as
  far from the window's bottom edge as the sides are from its sides (24
  points; 28 before): the lists end a little earlier in this place, so the
  queue's fade is over before the status begins — 28 points into the
  foot's band, not a whole band above the words. at the other end of that
  line, flush left and there all the time, what the library holds: titles,
  albums, how long it plays, what it weighs. `bibliothekszahlen` under
  `leiste unten` (`[ui] library_line`) shows it (`unten links`) or leaves it out
  (`aus`), here, under `super kompakt` and in a narrow window. what the
  status line says stands at the bottom right always (the key is no longer
  read). the keys are no longer read.
- `super kompakt` — the same line, set where the title bar was (in a window
  narrower than 1100 points it stands as `kompakt`, where the time and its
  rule still have room): on a mac in
  the band beside the window's three buttons (see above), elsewhere at the
  top with the flatter field, as far from the window's top edge as the sides
  are from its sides (under `kompakt` the line with the switch and `menü`
  likewise). its field is eight points narrower while shut (110 rather than
  118) and opens only nine points past the controls, and the time with its
  rule has a little more air either side, the same on both. a narrow window
  has its line of its own, as with `kompakt`.

a fresh install opens on `kompakt` (`[ui] playing_at`), and with the albums
in the track list (below, `[ui] albums_in_tracks`) —; a config that already
names either keeps what it says.

the side columns have their settings under menu → seitenspalten: under
`informationen` each part of an artist's column can be left out — `bild`,
`eckdaten` (kind, origin, years, style, musicbrainz's note), `wikipedia`,
`bibliothek und radio`, `mitglieder, gruppen`, `ähnliche künstler:innen`
(`[ui] info_picture`, `info_facts`, `info_wikipedia`, `info_library`,
`info_ties`, `info_similar`, all on). while `bild` is shown, `bildformat`
(`[ui] info_picture_wide`) says its shape: `quadrat`, a square of 176 points
at most (the default), or `original`, the picture in its own shape as wide
as the column and no taller than four fifths of that — for an artist
wikipedia's picture uncut where there is one, else the square; a station's
picture in the radio's column alike, as it came; `liedtext` sets the words at
content size or `klein` (`[ui] lyrics_size`) and whether timed words scroll
along (`mitlaufen`, `[ui] lyrics_follow`); `log` shows or leaves out each
kind (`[ui] log_hidden`, the kinds' words) and `exportieren` writes the
whole log as markdown, a day to a heading, to `kessler-log-<date>.md` on the
desktop; `andere künstler:innen` lists all, 10, 25 or 50 (`[ui]
others_shown`, 0 for all).

compilations: a record with no album artist, in one folder, by three or more
artists is a compilation. under one of its artists the track list shows it
whole — that artist's tracks as usual, everyone else's dimmed like the
queue's played rows, all under one heading that says `kompilation` under the
title and playable from anywhere in it. `kompilationen` under `alben` (`[ui]
compilations_whole`) switches back to the artist's own tracks only. only in
the shelf's own order, and not while searching. every track of a compilation
has its artist beside its title at label size, and the first column has a
`kompilationen` row under `zuletzt hinzugefügt`, as itunes has: every compilation in the
library, as records under their headings (no one artist named under the
title), the album column naming them `verschiedene`. menu → musik →
`navigationselemente` → `kompilationen` (`[ui] show_compilations`, on by
default) shows or hides it; not on the ipod.

repeat and shuffle stand beside the transport, or — with `wiederholen,
mischen: über der warteschlange` — at the top of the queue's column right
after its name, as apple music has them, leaving the header ←, play and →. `r`
and `s` work either way. while a station plays neither is shown, in either
place, and the menu bar's menu has no arrows either.

what the status line says, in the header and at the foot, comes and goes with
a fade of an eighth of a second.

in every place it is the same line: click it, or press `shift` + `p`, to jump to
what is playing, and a long one scrolls under the pointer.

the selection sits on a **marker** — a highlighter stroke the width of its
column, not a widget surface, which is why it has no border. its air is the
same on both sides by construction: the row is allocated wider than its text
and the text is inset, rather than the marker being grown outwards. growing it
outwards puts the right-hand padding beyond the scroll area's clip, so it shows
on the left and vanishes on the right.

only the column with the keyboard has a marker.

**row air**: every row of the columns has four points more above and below
its words than the window works out — about the air the plate keeps left and
right of them. all of it goes to the plate; the gap between two plates
stays. the menu's rows and tabs have the same, so their plates are the
columns' plates.

**margins**: the columns, the masthead and the foot stand at most 24 points
in from the window's sides, so „menü"'s plate is as far from the right edge
as `super kompakt` sets it from the top on a mac; the words of two columns
stand two points less than twice as far apart as from the window's edge. on a
mac the sides are where the first of the window's three buttons begins, so
the field and every list stand on one line down from the circles.

**arrows**: what is active has an arrow before it, pushing in from the left
over a sixth of a second and taking the name along — only on a row that
was on screen already: one coming back into sight, its view put away while
the radio or a podcast was started, or scrolled to, shows how things stand
at once — the artist and the
album of the track playing, the track playing in the queue, the option in
use in the menu's lists (the color schemes, the cover's halftones and the
like), the menu's open tab and the playing track in the track list, between
its number and its title. `alle alben`, `zuletzt hinzugefügt` and the other navigation items have it
while they are the row chosen, and no figure beside them — one counted
tracks, the next artists (the row the window opens on wears no marker until
the first key or click): they are views rather than names, and chosen, the
view is open; chosen, they keep their second tone — the arrow and the word
alike, in bold — rather than turning to the ink a chosen name takes, so
they stay apart from the names. so do the podcasts' views.

### the register

in the artist column, while it is in alphabetical order (a–z or z–a), each
run of names stands under its first letter, small, in the heads' color, as
`heute` and `diese woche` stand over the podcasts' episodes: the letter the
shelf files the name under (`(((microwaves)))` under m, `ääni` under a), `#`
for names beginning with a digit, and `andere` for names in another script.
the letters stand in the mono cut, as in the letter bar; `andere` in the
usual face.
**menü → musik → künstler:innen → register** (`[ui] artist_letters`, on)
turns it off. ordered by when the files came, there is none.

the podcasts' first column and the stations kept have one too, while they
stand a–z or z–a, under the first letter of the name as written (`#` for a
digit): **menü → podcasts → register** (`[ui] podcast_letters`) and **menü →
radio → register** (`[ui] radio_letters`), both on.

every small head inside a list — a register's letter, `heute` or `diese
woche` over the episodes, a record's name over its tracks in the plain track
list — stays at the top of the list, just under the column's head, while its
rows go by under it, as in a telephone book: the last one scrolled past the
top stands there on the ground, the rows fading out under it, until the next
head coming up pushes it out of the way. as on the iphone (unreleased). menu → darstellung
→ `kleine köpfe` (`[ui] heads_stay`) sets it: `bleiben stehen` (on, the
default) or `scrollen mit`, where the heads scroll on with their rows.

**the letter bar** (**menü → musik → künstler:innen →
buchstabenleiste**, `[ui] artist_letter_bar`, on in a new installation; a
settings file that does not mention it has it off): while the pointer
is over the artist column, the letters it has stand small in the mono cut in
the middle of the list's height, flush at the right with the figures — the
count in the head and at the rows' ends, stopping short of the divider
between the columns. the letters come in out of the right edge one by one,
each after its own short wait and at its own pace, and go back out the same
way. when the column's order turns round (a–z, z–a), the letters go out the
same way and come back in the new order. `andere` is `…` there. behind them
lies a panel of the ground, which only fades in and out with the pointer,
rounded at its left corners and so soft at its edge that what it covers fades
away under it, over the figures at the rows' ends. under the pointer a letter gets the plate the header's small words get,
the same air on every side of it. an arrow `←` pushes in from the right and
takes the letter along to the left, as a row's arrow takes its name to the
right: before the letter whose names are at the top of the column, and,
while the bar is pressed or drawn down, before the one under the pointer; a
letter clicked keeps it as long as the list stays where the jump left it,
even where the list cannot bring its names to the top (`andere`, `#`) —
once the letter has held for a moment, so it does not chase the list while
it scrolls. a
click on a letter — or a little to its left —, or the pointer drawn down the
letters with the button held, brings its names to the top — where the
register is on, its letter's head lands right where it stays while the
names go by, so nothing moves on once the jump has ended. in a short window
every so many letters stand, spread evenly.

### one artist, one row

a library collected over years holds "boards of canada" and "boards of canada",
a name with a non-breaking space in it, and one with a stray zero-width
character some tag editor left behind. they are one artist, and every other
music player treats them as one.

kessler stores a **key** beside each track — case folded, accents off,
invisible characters dropped, runs of whitespace collapsed — and groups and
filters on that, never on the text as typed. the name shown is the spelling
most of the tracks use, with the alphabetically first as a tiebreak, so the
answer is the same on every run. albums are keyed the same way, on the pair
(album, artist), because two different *greatest hits* are two albums.

the spelling in the file is never touched. this only decides what belongs
together.

### covers

covers are pulled out of the tags once, during the scan, and written to
`artwork/` beside the database as tile-sized jpegs — one per album, not one per
track. a thousand albums is a few tens of megabytes there. on screen, only what
is visible is ever turned into a texture, on a thread of its own, so a long
list fills in as it scrolls instead of stopping the window; until a cover is
there its place is the blank tile. what is held at once stays under 48 mb
and under 64 covers, a few screenfuls; a cover in its own colors is held at
the size it is drawn at, not the 400 pixels it is stored at.

screened covers are dots of the ink on the ground. on a dark ground the dots
stand where the picture is light; on a light ground, where it is dark — so a
cover is never its own negative, whichever scheme is on. that goes for the
headings in the track list, the cover beside what is playing and the artist's
picture alike.

the cache is disposable: nothing in the database points at it, the file names
come from the album's own keys, and deleting the folder costs a rescan and
nothing else. an album with no embedded picture gets the same quiet tint the
search field uses, with its initial in it.

### the music, seen

a picture of the sound, in the search field, drawn out of a tap sitting in the audio path between the decoder and the
output, copying frames into a ring buffer as they go past. nothing is decoded
twice and nothing is guessed from the track's tags — what you see is what is
leaving the program. with nothing playing, the field is a field.

**menü → darstellung → leiste oben → `suchfeld`** is a page with every picture at once, each moving in a small field of its own: to the music while something plays, otherwise to made-up vibrations, as the screen saver's (numbers, never sound). they keep their own place, so the book is not read on by looking at them. a click takes one: `nichts` (the default on a first start
the scope is what kessler costs most while music plays; a config that has it
keeps it), `vektorskop`, or one of the quiet pictures (`[ui] field_picture`,
with `field_spectrum` on) that move only in the frames the time under the
title asks for anyway — four a second in front, one with `1, mit der uhr` — and ask for none of their own while a track plays, so they cost
nothing more than the field empty (on the air, where there is no time to
move on, once a second). all of them stand in the same coarse cells, the
field sixteen cells tall (a config naming it gets the scope): `schlange`, a
snake of dots that goes after a dot, eats it and grows, swerves on a loud
moment, and starts again small with the next track — hold `x` and the arrow
keys turn it (one step a tick, as it goes anyway; into a wall or into itself
and it starts again small; let go of `x` and it finds its own way);
`mandelbrot`, a zoom into the mandelbrot set towards a point where it
spirals, as deep as the track is far along — at the end about ten thousand
million times — in rings of tone round the set, from ink to none and back,
screened by blue noise in cells half as big as the others', the set itself
solid, worked out again only when the time under the title moves (on the air
one dive every ten minutes); `leben`, the game of life on the field, seeded
with the cover screened into dots (without one, at random), one generation a
tick, a glider dropped on a loud moment and new ones when it goes still;
`kugel`, a ball, lit from the upper left, rolling round the field a cell a
tick the way the logo of a dvd player waiting for a disc does, screened
another way at every wall it bounces off — ordered dots, lines across, down
and aslant, clustered dots, noise, a checkerboard. its edge is always inked,
a thin outline one cell wide. in the menu's head every one of these pictures
sits on a square plate the color of the search field, with the same rounded
corners (the ball all of them), as it does in the field itself. paused, the
plate stays and shows the app icon's k (the ケ in japanese) instead, until
the music goes on. the k stands there whenever nothing plays — paused,
stopped or before the first track, whatever the field shows — and it is set
in the window's own typeface, at its width and its bold (a face without a
weight axis gives the icon's k). where the icon is `zeichnung 1` it is that
face instead. also while something plays and the field
shows no picture (`nichts`). `zarathustra`, nietzsche's „also sprach
zarathustra" filling the field in misaki's 8 × 8 dots, a dot a cell: three
lines edge to edge, justified (the space between words shared out, words
hyphenated by german rules of thumb — one consonant goes with the vowel
after it, of several the last does, ch, ck, sch, ph, th, qu and a stop
before r or l stay together — not by a dictionary; in the menu's head, where
a line holds only a few words, as a wall of text letter after letter to the
right edge, the words broken anywhere, without a hyphen), going up a row of
dots a tick (a line every two seconds; nine lines filling the screen saver)
— only while something plays, and on from where it stopped last time: the
place is kept as `book_at` in `[ui]` (a byte into the book), written every
half minute of reading. the text is the german second edition of 1893 as the
internet archive read it off its scans; the odd misread word remains.
umlauts are the small letters with two dots above; misaki has no capital
umlauts nor the low „, so kessler draws them in its manner. how many steps a second the
quiet pictures take — all of them alike — is `schritte je sekunde`, set in straight
under `suchfeld` in darstellung (`[ui] field_rate`; the saga alone had
its own): 1; 2; 4 (the default), on the clock's own quarter seconds, so no
frame more than an empty field; or 8. all of them on the quarter second's
grid the rule under the title is drawn on — a file that says 5 is read as 4,
one that says 6 as 8. the quiet pictures fill the field to its edge its
rounded corners cut off them as by a mask; the book keeps a dot's width of
air at each side, the same left and right (the right was a dot wider), and
each place that shows it — the field, the menu's head, the screen saver —
reads on from its own line's end. at 1 the time under the title moves on the
second too, and the window draws once a second. on a station the same steps,
which then ask for frames of their own.

`kessler saga`, a little figure walking in the middle of the field, fifteen
frames of 15 × 26 dots, a frame a tick, while things go by it right to left,
near ones faster than far ones. far off, half there in dots and at a quarter
of its pace: towers of capsules, domes, lattice masts, slabs of windows. at
half its pace: timber frames under gables, masts with a wire slung between
them, heaps of rubble, walls in steps, the arch of a ruin, a palisade — and
seldom something big: a stack of capsules round two shafts, a water tower, a
crane with its hook let down, a tower of roofs. on the ground at its own
pace stones, grit and tufts; now and then a block of rock or a post in front
of it at twice. the world is as busy as the music was when a thing came in
at the right edge — quiet, a few things; loud, many, and birds in the sky —
and one stretch of the walk in three is nearly empty, so the figure walks
through open country now and then; what has come in stays until it has gone
out at the left. the first time the saga is shown in a run of the program —
with the first track — a small „kessler" comes down from the top to the
middle of the field and stands there a moment before the walk begins, as the
maker's name does when a game starts on the gray handheld of 1989. then the
figure walks in from the left edge through the empty field to the middle,
where it stays, and only after that the country comes in from the right. how
quickly it walks is `schritte je sekunde` under `suchfeld` in darstellung, as for
every quiet picture (see below). everything is drawn in the figure's own
dots, as many pixels to a dot as the field's height allows for the figure
(where the scene is taller, the row of air above goes first, then the row it
walks on — on a retina mac the field is 52 pixels, two a dot; the screen
saver draws it the same way, bigger) — and what goes by behind it stops a
cell short of it, so it always reads in front.

the walk goes in parts of 480 steps — two minutes at 4 a second. most of
them are as above; about one in three is something else, each kind rare, the
same part always the same kind:

- **wide** (one part in twenty): after a while the view draws back, in half
  steps, until four cells of the scene make one — the figure a few dots tall,
  still whole — and it crosses wide ground, half the way empty, past
  buildings far bigger than anything else in the saga: a tower under a
  broken pediment, a front with a round window and a keystone, arcades in
  curves one before the other, a ziggurat with a ball on top and a column
  beside it, solids stacked like toys, a square gate with a square turned in
  it. what stands between dissolves as the view goes back; the sky and the
  ground stay. before the part is over it comes close again.
- **companion** (one in fourteen): a small dog-like creature comes in from
  behind, walks just ahead of the figure at its pace for most of the part,
  and runs on out at the right.
- **little figure** (one in seventeen): a second, smaller figure, 11 × 17
  dots in four steps, comes by. one time it comes the other way, stops in
  front of the big one, lets it go by, looks after it and goes on; another
  it comes from behind, passes, waits further on looking round until the big
  one is nearly there, walks along beside it for a while and then on ahead.
- **night** (one in sixteen): stars come out, some going out and on again,
  now and then one a small cross, and a thin moon stands up at the right; they go again at the part's end.
- **rain** (one in twenty-five), slanting streaks; **snow** (one in
  thirty-three), flakes drifting down.
- **still** (begun in one part in twenty-five, and going on through the
  two after it — about six minutes): next to nothing comes in from the
  right, whatever the music does, so the country empties as what is there
  goes out at the left; what is far off, which would take minutes, fades
  cell by cell as into haze. then the figure walks through open ground, a
  grain on it here and there, small stars in the sky — single dots, now
  and then a cross of five — until the world fills again.

besides, very seldom, a creature comes the other way, or trots the same way
slower and is passed. every creature is made differently — longer or
shorter, its legs long or short, its ears up or hanging, its tail up, down
or wagging. among the big things far off, one in eight is a front under a
broken pediment with a ball in its gap, or a ball on a cube beside a
column.

`zeiger`: two moving-needle instruments behind the field, as a tuner of the
seventies had them under a strip of glass — the field is the window, and
each instrument a thin arc of scale
with a needle in the ink the field's other pictures are drawn in, turning on a pivot below the field's edge, so
only its upper part is seen — short ticks standing on the arc, five along the
level's and one in the middle of the balance's. arcs, ticks and needles are a
cell thin, in cells of a
point — finer than the other pictures', two dots across on a retina screen —
and screened by the same method — all but the needles' edges, softened a
little so they do not step as they turn; the words under the arcs are set in misaki,
a dot of it a cell, between the scale and the needles, which pass over them.
on the left `pegel`, how loud it is (from 36 db below full scale to full
scale); while a station plays it reads
`feldstärke`, how much the network has brought ahead of what is heard —
half the store's room is full scale, so a stalling stream sinks it. on the
right `mitte`, where the sound stands between the two speakers: upright
while they are balanced, leaning to whichever side is louder. the needles are not set to their reading but pulled towards it, a
spring and a damper on a little mass, so they take a moment to get there, go
a hair past and settle; paused, the left one sinks to its stop and the right
one comes upright. the needles take `schritte je sekunde` of their own —
set in straight under `suchfeld` while `zeiger` is chosen (`[ui]
meter_rate`): 24, 12 (the default), 8 or 4 — while they move and the window
is in front, and none otherwise. every one of those is a whole number of steps
to the quarter second, on the same clock the time and the rule under the
title tick on, so each frame the clock asks for is one of theirs and none
comes in between; each frame is the whole window drawn, so the rate is what
they cost. the scale and the words are drawn once for a size, a screen and a
word, and only the strips the needles were in and are in are drawn again; the other places the field's pictures go — the
menu's head, the touch bar, the screen saver — have no picture for them.

**the scope.** a vectorscope draws two signals
against each other, one across and one up, and lets the beam trace whatever
shape the pair makes — a studio's way of looking at a mix, and, drawn as lines
that glow and fade, the most musical picture there is: every shape in it is
the actual wave, not a reading of it.

the field holds one figure, wide, with every register inside it. seven
band-pass filters split what the card is playing; each register draws the left
channel of its band against the right channel a quarter of a wave later, which
turns a note into a ring — mono records included — and a noise into a tangle.
the registers are drawn *inside* each other, the lowest outermost and each one
above it a ring further in: a bass drum blooms at the rim, a voice knots the
middle, a cymbal throws a burst of short strokes at the center, their lines
crossing wherever two registers are busy at once.

each register's *size* is measured against how loud it has been
over the last second, so every register fills its place when it is busy and
shrinks when it rests — which is the rhythm. its *brightness* is its share of
the music right now, lifted a little per octave because music loses energy
going up; without that, one low note drew every register at once, each scaled
up to fill its place from whatever leaked into it.

what is drawn is light rather than lines, the way a scope's phosphor works:
every sample leaves the same amount, spread along the stroke to the next, so
where the beam moves slowly the stroke is bright and where it jumps it is
faint. the light halves every thirtieth of a second, so a figure trails its
last few shapes as ghosts, and the gray is screened into dots at the screen's
own pixels with whichever screen the covers use. about a hundred thousand
multiplications a frame, and none while nothing plays or the field is in use.

**the field changes hands.** while the picture is drawing, the word `suchen`
fades out of it — `suchen` is a label, it names what the field is for, and
naming it is exactly what is not wanted while something else is using it. move
the pointer over the field, or put the keyboard in it, and the two trade
places: the word comes back and the picture goes, so the field is a field
again. a pointer over it is enough — no click needed, because somebody moving
the mouse there is already on their way to typing, and a field that only
clears itself once you have clicked is one you have to click twice.
words typed and left in the field keep it too, until it is empty again, so
the picture never runs over what is being searched for.

what is *typed* in the field never fades. that is not a label; it is what the
columns below are showing, and hiding it would be hiding a fact.

### the masthead

the top line is symmetrical on purpose. the search field is cut to exactly the
width of everything on the other side of it — `vol` and its rule, the view
switch, the device, `menü` — so the two ends of the line weigh the same. the
controls stand one gap apart, text to text, and `vol` a little closer to its
own rule than to anything else, because the two are one control.

### what it costs to leave open

standing still, nothing. the window draws only when something happens, so an
idle kessler with nothing playing uses no processor at all — which is the
number that matters for a program meant to stand open all day.

what costs is whatever moves, and not because moving it is expensive: the
picture behind the search field is one small texture. it is that moving *anything* in an interface of this kind
means redrawing the whole window — all four columns, every row of type — for
that one frame. so the frames themselves are what is rationed:

- **twenty a second** for the scope while the window has the keyboard — or
  twelve or eight, **menü → darstellung → leiste oben → suchfeld → `bilder je sekunde`** (`[ui] scope_rate`), shown while the scope is on (on linux on arm, a raspberry pi most likely, it starts at twelve, and the window's own rate under `sparsam` at thirty); each of its
  frames is the whole window redrawn, so this is most of what kessler costs
  while it is looked at. the light fades by the clock, not by the frame, so
  the afterglow lasts as long whatever the rate. the pointer and the keys
  get as many as `sparsam` allows. there is a fourth, `4, belichtet` (`scope_rate = 4`): four pictures a second, each long-exposed —
  everything heard since the last one is laid down in twentieths of a
  second, as the twenty a second would have drawn it, on a plate whose light
  lasts longer (a fifth of a quarter of a second ago is still there), so
  each picture holds the strokes of the five it stands for. it moves in
  stills rather than running, and costs about a fifth of the twenty a
  second. the scope in the menu's head is exposed the same way. there is a
  fifth, `1, mit der uhr` (`scope_rate = 1`): one picture a second,
  the whole second laid down at once, drawn in the frame the clock under the
  title draws anyway — and the rule then moves once a second too, so while
  music plays the window is drawn once a second in front as well, as it is
  in the background (about a tenth of what the twenty a second cost,
  measured on linux). the ring of sound kessler keeps for the pictures holds
  three seconds at cd rate for them.
- **one a second** while it does not: the scope fades out over half a second
  and stays out, and only the clock ticks over, on the second. it fades back
  when the window comes to the front again.
- **none at all** when nothing is moving.
- **one a second** while the window is minimized, covered, or put away with
  the red button — the music plays on and the queue moves on, but nothing is
  worked out for a picture nobody can see.

a pause longer than ten seconds ends on a freshly opened output, and an
output that goes away or changes while kessler holds it — the lid closed,
headphones taken off — is opened again where the track stood (play could be
pressed after a pause and nothing was heard). the sound card is let go of
when there is nothing to play. an open output never stops — with nothing to
play it sends silence to the card all day, and on a mac a running output
keeps the machine from going to sleep by itself. so the device is opened
when the first track starts, and closed again twenty seconds after the music
stops, or five minutes into a pause; pressing play after that opens it again
and carries on where it was. a side effect worth having: it opens on
whatever the system's output is *then*, so headphones plugged in while
nothing played are the ones it plays through. and while it plays, it looks
every three seconds whether the system's output is still the one it opened:
another chosen in the settings — bluetooth headphones made the default — and
it opens that one and goes on there from where it was.

on linux the sound goes through pulseaudio — or pipewire, which speaks it —
wherever such a server runs, to the output chosen in the system's settings,
bluetooth headphones too; kessler shows up there under its own name. with
no server, through alsa's default as before.

the ipod watcher looks at what is mounted every two seconds, and only at the
names: looking inside a volume for an ipod wakes a sleeping external disk, so
that is done only when the list of names changes.

the spectrum behind both pictures is only computed when one of them is on
screen. it used to run on every frame that anything was playing, whether or
not either picture was switched on.

### the albums in the track list

**menü → musik → alben → ansicht** switches between `eigene spalte` and
`in der titelliste`. combined with the track list, the album column
goes, and each record stands as a heading over its own tracks — its cover,
and beside it three lines: its name in the bold cut, under it whose it is
(when the list is not one artist's, and not on a compilation), and under that,
a size smaller and in the color `flac` has beside a title, the facts — how
many tracks, the year, the genre, and always last the bitrate.
without an artist to name the facts stand right under the name, and go on
to a third line, broken after a `·`, where they do not fit beside the cover. beside a small
cover the lines can be taller than the cover; then the cover stands in their
middle. otherwise the lines stand in the cover's middle as the eye sees it:
as much room from the cover's top edge to the x-height of the name as from
the baseline of the last line to its bottom edge. a station's name and facts
stand beside its picture the same way. the heading answers the hand as the album's row
does: a click takes all its tracks, a double-click puts the whole record,
and only it, at the end of the queue and plays it, a pull carries it, a
right-click opens the album's menu. the list is always in the shelf's own
order there — every record under its heading, in its own running order — so
there are no heads over the figures. a record is shelved under its album
artist and its earliest year, so one whose tracks name several artists or
disagree about the year stays under one heading (on the ipod's shelf it came
apart, and its count of records ran higher than the device column's): the
column is headed `alben`, like the other columns on the same line, with how
many records and tracks it holds at the right.

what belongs to the record moves up into its heading: of the columns switched
on under menu → musik → titelliste, `jahr`, `genre` and `hinzugefügt`
are said once in the heading's line of facts, and the rows keep only
`wertung` and `plays` from there. `nr`, `bitrate` and `länge` have switches of
their own for this view (`[ui] merged_number`, `merged_bitrate`,
`merged_length`; `nr` and `länge` on to begin with, `bitrate` off): while it is
chosen, `titelliste` shows these three in place of the plain list's, and
leaves out `album`, which is not shown at all — the name is the heading.
`bitrate` is said at the end of the line of facts — `320 kbit/s`, or the
span its tracks have, `319–320 kbit/s` — and not in the rows, which have no
head to name a bare figure. the menu only lists what the view in use shows.

**a column of its own for the right-hand side.** the combined view has one
name column fewer, and that room goes to the right: the ipod, the artist
information and the log get a column of their own beside the queue and the
lists, instead of lying over them. the queue and the lists stay on the left,
the rest on the right, and each side opens and closes by itself — `w` or `u`
on the left, `a`, `t` or the ipod on the right. with one side open it stands
where the fourth column always stood; with both, the second one takes its
width out of the track list. the row in this view is dealt out evenly — half each with two columns, a third with three, a quarter with four — and stays so as columns open and close (`[ui] merged_even`). dragging a divider ends that and the widths are yours, however columns open and close afterwards; a double click on a divider makes the row even again. the divider between the two moves the boundary
only, the way a tiling window manager does (`[ui] side_share`; unset, as wide
as the queue). in a window too narrow for five columns the right-hand side
lies over the queue, as it does in the other views.

**alle spalten nebeneinander** (`[ui] all_columns`, off by default, to try
out): the right-hand side is no longer one column but one for each of the
information, the lyrics, the other artists, the ipod and the log that is open,
in that order, side by side right of the queue or the lists. opening one
leaves the others open, and each slides in and out by itself (as every column
does, so a slow frame does not hold it back). every column on the row is then
the same width — the name columns, the track list, the queue and each of the
side, however many are open; widths dragged earlier do not count, and the
dividers cannot be dragged while it is on. it needs the same width as a column
of its own for the side, and then works in the view with both name columns
too; in a narrower window everything is as before, one at a time.

**navigationsdarstellung** (menü → darstellung) says where the navigation items stand,
as three small windows to choose between: `über den künstler:innen`, as they come,
between the column's head and the names; `über der überschrift` (`[ui]
filters_over_head`), over that head; or `als eigene spalte` (a beta, `[ui]
filters_apart`), in a window wide enough. over the head they scroll away with
the list, and the head — `künstler:innen`, `stationen` or `abos`, with its order
and its count — goes up with them until it is level with the heads beside it,
and stays there while the names go by under it; a letter clicked in the letter
bar comes to stand right under it. a list on the radio (`länder`, `entdecken`)
and what a search found have their head on top, as ever.
as a column of their own the rows over the artists (`alle alben`,
`zuletzt hinzugefügt`, `genres` and so on), over the stations (`länder`,
`gemerkte lieder`, `entdecken`) and over the podcasts (`neueste`, `offen`)
stand in a column of their own, `navigation`, before every other. which of them
there are is set where it always is, under `musik`, `radio` and `podcasts`. on
the radio the column begins with `alle`, every station kept, and the arrow
stays at the list one has gone into; `gemerkte lieder` opens in the stations'
place too, under its own head with `zurück` back to the stations, and the
station a song was kept from stands beside it. over the podcasts the column
has `alle abos` after `neueste`: it opens the podcasts followed in the column
beside it, which stand in the episodes' place until one is chosen, half the row each where nothing
else is open (as every item here is until an episode is chosen); a podcast chosen
there opens its episodes beside it, sliding in as `informationen` does, and
another item chosen after it slides the podcasts' column out again. every
other item, `neueste` among them, opens its episodes right beside the
column, in the podcasts' place. on the radio `länder` and `genres` open in
the stations' place, and a land or genre chosen there opens its stations in a
column beside them, sliding in as `informationen` does (and out again when
the same or another item is chosen), the lands or genres staying where they are with the one
chosen marked: `↑` `↓` there choose another, `→` goes to its stations, `←`
to the navigation items, the land or genre staying chosen, and from the stations `←` comes back to them. so each
item opens in the column beside it, and what that column holds opens beside
it in turn. it is one column of the row like the
others and as wide as each of them, a quarter of it with four, so it grows and
shrinks with the window as they do. a drag on the gap after it makes it wider
or narrower (`[ui] filters_share`), a double click there makes it as wide as
the others again. over the music the column begins with `alle
künstler:innen`, which opens the names, and `alle alben` after it, every
record with no names beside it. the names open as `genres` opens theirs: they slide in once it or a name is chosen, and
away again with any other item, so that what `alle alben`, `zuletzt
hinzugefügt` and the others show stands right beside them. with `alle
künstler:innen` the names stand where the records would; the records come
beside them once a name is chosen (`→` on a name chooses it too). `genres` is
the same: the genres stand in the column beside the navigation items, and the records
come once a genre is chosen. an item that only puts something else in that
column changes it at once. a column that comes or goes — the records beside a
name or a genre once one is chosen, and the names, genres or records that are
no longer needed when another item is chosen after them — slides in and
out as `informationen` does. beside `alle alben`, `alle künstler:innen`,
`kompilationen` and `genres` stands how many there are (while searching, of
the records, names and genres what the search finds); the rows by when show a
part of the library and have no figure. the figures of every navigation item, over the
music, the stations and the podcasts, are small, a bare count in the figures'
cut, and in the tone of the navigation items' names; how many episodes are new stands in
the accent. on opening the window the names are away.
with `alle alben` switched off there are neither of the two rows, and the names always
stand. under the navigation items, with a little air between, stand the columns that can be
opened in the view: `listen`, and how many there are, and `warteschlange`; then
`informationen`, `liedtext`, `andere künstler:innen`, `equalizer` and `log`.
a click opens one as its key does, a second click
closes it; one that takes another's place is there at once. they are not
among the navigation items: the item chosen stays, and what it shows stays where it is, to be
dragged from there. while its column stands there a row has an arrow, beside
that item's own — with `alle spalten nebeneinander` several have. on the radio and with the ipod there are no `listen`
and no `warteschlange`, on the radio no `andere künstler:innen` either, over the podcasts no `listen`, `liedtext` and `andere
künstler:innen`. the column stands there whichever navigation items are switched on; on the
radio once a station is kept. by keyboard `↑` `↓` go through all of its rows, the
navigation items and the columns to open, and only move the mark: the row marked has the
darker plate, the one set its arrow. `enter` sets the row marked — chooses the
navigation item, opens or closes the column — and the keyboard stays there. `→` goes to
the column beside it; an item marked and not set yet is set on the way, a row
that opens a column opens none. in the column beside it a name, a land or a podcast is
only stood on at first, and the item holds — the next `→` goes on to what it
shows, and only `↑` or `↓` chooses it (`enter` too, `a` puts a name's tracks into the
queue). `←` from there goes back into the column, onto the item set, a name,
land or podcast chosen staying chosen; up from the first of them stays on it. `tab`
takes the same steps. it needs a window about 1220
points wide; in a narrower one, or with none of the rows switched on, they
stand over the list as before.

**leiste unten**, after `leiste oben` under `darstellung`, holds what is about the
bottom line. **rand unten** (`[ui] columns_to_edge` off when it is on;
off by default): on, every column stops a margin above the window's bottom
edge and the margin is always as tall, with words in it or none; off, the
columns run down to the window's very edge, their lists cut off there
without a fade; nothing moves for what the status says in the corner: its
words get a soft field of the ground behind them, the list fading away
under it, and a list scrolled to its end stops a little above them. set in under it, and only there with the margin
on: `bibliothekszahlen` (see above) and
**uhr** (`[ui] foot_clock`, off): `uhrzeit` or `datum und uhrzeit` at the
foot's right end, faint as the library's counts at the other, as the
language writes them (`24.11.2026  7:00`); what the status says then stands
left of it. while the queue is put away, the foot's right end (left of the
clock) says what it plays next — `danach` and the track, at most a third of
the window — and a click opens the queue; nothing when nothing comes next, or
while a station, an episode or the ipod's shelf is on. the queue stands only in
the music: in the radio or the podcasts, `danach` is there even with the queue
open, and a click goes to the music and opens the queue there. for 20 seconds
after the queue is put away or the next track changes, and while the pointer
rests on it, it names the title and the artist; then it draws in to `danach`
and the title alone, and stays. it comes and goes with the status line's fade — in quickly, out slowly. the margin can be on with neither.

**ansichten überblenden** (`[ui] view_fade`, on): a change of view — the
music, the radio, the podcasts, the ipod — comes up out of the ground under
the header, over the twelfth of a second the menu fades in with, rather than
standing there at once.

the rows over the names are the navigation items, and the first thing in the menu
under **musik**, each `an` or `aus`: `alle alben` (`[ui] show_all_artists`),
`zuletzt hinzugefügt`, `zuletzt gehört` (`[ui] show_heard`), `lange nicht gehört`
(`show_unheard`), `kompilationen` and `genres` (`show_genres`); the two by
hearing and the genres are off until switched on, and none but `alle alben` is there on the ipod. under **podcasts** they are `neueste`,
`offen`, `heruntergeladen` and `gemerkt` (`[ui] podcast_newest`,
`podcast_open`, `podcast_fetched`, `podcast_starred`), all on; one switched
off while it is shown gives way to the newest episodes.

menu → musik → `navigationselemente` → `zuletzt hinzugefügt` (`[ui] show_recent`) shows the
`zuletzt hinzugefügt` row or hides it; hidden, the lists lose their row of the newest
tracks too and the window opens on the whole library (the ipod keeps its
`zuletzt hinzugefügt` list). `zuletzt hinzugefügt` shows 80 tracks at first, and
scrolled to the end of the track list it fetches 80 more, and again.
under `zuletzt hinzugefügt` the list is read as records too: the newest record first,
each one whole and in its own running order, until there are about as many
tracks as `zuletzt hinzugefügt` shows.

menu → musik → `beim öffnen zeigen` says what the music opens on: any of the
rows switched on under `navigationselemente`, `kompilationen` or `genres` as
much as `zuletzt hinzugefügt` (the default), and with the navigation in a
column of its own `alle künstler:innen` too. the first column comes back to the
same row when a search is cleared or the ipod is left. `alle alben` can always
be chosen, with its row or without. if the row chosen is switched off, the
window opens on `alle alben` until it is back on. it takes effect the next time
kessler opens (`[ui] opens_on`: `alben`, `namen`, `neu`, `gehört`, `ungehört`,
`kompilationen` or `genres`; while it is empty, `start_on_recent` decides
between `neu` and `alben`). with no row but `alle alben` to choose, the setting
is not there.

`zuletzt gehört` is the 80 records heard last, the latest first, and `lange
nicht gehört` the 80 left alone the longest, the longest ago first: those with
no track heard for thirty days. one never heard counts from the day it came
into the library. both show whole records; where the albums have their column,
it says when each was heard, or `nie`. the list stands as it was when the row
was chosen, so a record put on from it does not move away under the hand; a
click on the row asks again.

`genres` opens a column beside the names, in the records' place: `alle`, then
the genres a to z. the records are away until a genre is chosen; then they
come beside the genres, sliding in as `informationen` does, and the genres
narrow to their own width and take their room out of the track list. opening
the genres changes the columns at once; closing them once a genre is chosen
slides them out. a
second click on `genres`, a click on the column's head — `schliessen` under
the pointer — or any other row of the first column closes it. `→`, `←` and
`tab` go through it as through every other column, a double click on a genre
plays all of it. a drag on the gap after it makes it wider or narrower
(`[ui] genres_share`), as wide at most as the track list has room to give. in
a narrow window it is one of the columns that slide. a
record stands under one genre, the one most of its tracks name, in small
letters so that `Techno` and `techno` are one; `other`, `unknown` and the like
and id3's old numbers count as none. the row is there only where the tags name
a genre. with the counts beside the artists on, the genres have theirs, in
tracks alike; with the artists counted in their head, so are they.

with `in der titelliste` chosen, the same menu section has, set in
one step under `ansicht`, the headings' cover: `cover` (an / aus — without,
a heading is its lines of words; `[ui] heading_covers`) and
`covergrösse` (32 to 256 points — `[ui] heading_cover_size`; never wider
than the column). the cover's size also chooses the heading's lines: beside a
cover at least as tall as three lines of words (about 50 points in muto, 57
in asap) the heading has three; beside a smaller one, two — the name, and
under it the artist in the plain cut and the second tone and after it the
facts small and in the color `flac` has, at the same distance `flac` keeps
from a title: `cave   4 titel · 2011 · 320 kbit/s`. without a cover, three.
the slider goes in ratios rather than points — each doubling has the same
length. from 140 points up, and wherever the cover takes more than a third
of the column, the record's lines stand under the cover rather than beside
it. how it is drawn is `bilder`'s, below. after them, `titelzahl` (`[ui]
heading_count`, on) says whether a heading's facts begin with how many tracks
it has — `9 titel · 2006` or `2006`. `unter dem namen` (`[ui] heading_plain`)
is `abgestuft` (the default, as above) or `eine zeile`: the name, and under it
one line at the reading size and in the second tone, whatever the cover's
size — `thou · 2020 · 16 titel · 320 kbit/s`. nothing in the menu is set in more than one
step.

### pictures

**menu → darstellung → bilder**, a page of its own, says how every picture is drawn: the covers
on the headings and beside what is playing, the artist's picture under
`informationen`, the turning iPod in the device column. one choice after the
other, each beside a test card drawn that way at once. first `stil`:
`gerastert` (screened into dots in the ink, the default), `eingefärbt` (no
dots at all, the picture itself in the one color) or `im original`. only
under `gerastert` follow `raster`, `feinheit` and `töne`; the raster chosen
is kept (`[ui] raster_before`) while another style is. `raster` is how the
dots are laid down: geordnet, halbton, streuung, atkinson, rauschen, blaues
rauschen — blue noise, dots as scattered as the grain's but kept apart, no
clumps and no holes — and zhou-fang — an error diffusion whose shares and
threshold change with the tone, without worms or checkerboards. `feinheit`
(from a mosaic to nearly the
picture back; under halbton how far apart the dots stand — round dots on a
45° screen, worked out at the screen's own pixels, as print has them, and in
three or four tones each tone on its own angle, 15° and 75° beside the ink's
45°, as the plates of four-color print lie) — `[ui] cover_dither`, `dither_method`, `dither_fineness`.
last, under every style, `umrandung` (`[ui] picture_outline`, off at first) draws a hairline, one
pixel of the screen, inside the edge of every picture — and of the tile
with an initial that stands in for a missing one — round its corner:
`zart` in the third tone, `tinte` in the ink, `akzent` in the receded accent the drawings are in.
the test card: a ground running from dark to light for the tones, a lit ball
for a soft passage, a flat triangle and a flat square for slanted and
straight edges. it is drawn by kessler itself, not a file and
nobody's cover. `töne`
(`[ui] dither_tones`, `2`, `3` or `4`; in four, the scheme's faint tone
stands under the accent for the lightest parts — the ink, the accent, the
faint tone and the ground): in three, a second color stands between the ink
and the ground, where the picture is half light: the scheme's accent. where
the third would be the color the picture is drawn in — the record playing
is in the accent — it goes half way to the field instead. every method works
in three tones, deciding between the two levels a pixel lies between. the
colors between the ink and the ground are each at their share of the way
from the ground's lightness to the ink's — a half in three, a third and two
thirds in four — taken from the scheme's own colors: the accent where it is
about as near as any, otherwise the scheme's color nearest that lightness
(a colorful one before a gray), brought the rest of the way keeping its
hue. on a light ground they are also taken down to a quiet colorfulness, so
a full red under dark ink no longer outshouts the picture. the screen saver keeps its own `raster`.

### allgemein

the menu's first tab. `sprache`; `mausrad` (`[ui] scroll_speed`): how far a
notch of a mouse wheel scrolls — `normal` five rows on linux, about as far
as a browser goes there, and 40 points on a mac as before; `langsam` two
thirds of that, `schnell` two thirds more. on linux a trackpad's or a
trackpoint's own distances go twice as far as they come, by the same steps;
on a mac they are left as the system sends them. a notch is spread over a
few frames; what is left of it goes only where the wheel was turned — moved
more than 24 points off from there, the rest is dropped, so a column the
pointer moves on to does not scroll by itself. rows scrolled out of sight
are not laid out or drawn at all, so a long list scrolls as lightly as a
short one. and under `funktionen` what kessler does at all, each on or off:

- `musik` (`[ui] music`, on). off, kessler is a radio or a podcast player
  and nothing else: `musik` leaves the masthead's switch, the radio, the
  podcasts or the ipod stand in its place, whichever is on, the folders are
  not read at the start, nothing of the library is held (no artists, records
  or tracks read, and the library's figures not shown over the radio either)
  and the loudness of its files is not measured — read and measured again
  once it is on — and a track of the library that plays stops — and leaves
  the header: the queue keeps it. nothing starts one either — not play,
  `space`, `n`, `p` nor the keyboard's media keys — and nothing of it goes
  to an ipod (on it what is there stays to be looked at and played). with
  everything off the window shows a drawing by felix h-w of someone stacking
  pots (in the scheme's receded accent, a little over half the room high,
  left out in a window too low for it) and under it `alles ist
  ausgeschaltet`, `musik, radio oder podcasts unter menü → allgemein
  einschalten` under it (a click opens the menu on that tab) and under that
  `oder 1 für musik, 2 für radio, 3 für podcasts`, the digits on small
  square plates, their middle on the middle of the words' x-height, a little
  more air beside them than between words (square and set so). the hint is
  in the small type, and the line at the top — search, what plays, the keys,
  the volume — and the library's figures at the foot are gone: there is
  nothing to play. only the menu's `•••` stays in its corner, and where the
  library's figures stood, bottom left, which kessler this is — name,
  version and commit, as the menu's head has them; gone again as soon as
  anything is switched on.
- `radio` (`[ui] radio`). off, the radio's tab is gone too.
- `ipod` (`[ui] ipod`, on). off, kessler does not look for an ipod, lets go
  of one plugged in, and the ipod's tab is gone.
- `podcasts` (`[ui] podcasts`, off). on, the masthead's switch offers
  `podcasts`.

`über cloud-ordner abgleichen` (under allgemein) and `musik aufs iphone` (under musik, below the
library) each stand behind `aktivieren` (`[ui] sync_on`,
`[ui] to_phone_on`). a line under `musik aufs iphone` says that it copies, one
way only. under the sync's rows, on or off, a few short points say what goes
along (`was`), with which devices (`mit wem`), where it is kept (`wo`), what
happens when two change the same (`zugleich geändert`), what is not included
(`nicht dabei`) and what only goes to the iphone (`nur zum iphone`). off, only
the switch and these words are shown, and `aufs iphone` leaves the right-click menu. both are off on a
first start; in a config from before the switch, unsaid, both are on where a
sync folder was chosen already (`aufs iphone` also over wi-fi).
switched off, the abgleich keeps its folder but looks no more.

under `über cloud-ordner abgleichen` (`sync_folder`): the stations kept (with their order), the
podcasts followed, where their episodes were left and the songs kept, kept alike with kessler
on the iphone (unreleased) and on other computers — no account, no server. `ordner`
asks for a place that keeps itself alike elsewhere (icloud drive, syncthing,
nextcloud) and there takes the folder already in use, whatever it is called, or
makes `kessler abgleich`; a folder chosen that is empty is taken as it is.
where another device made its own `kessler abgleich` inside the folder in use
here, the two would never meet: `zu „kessler abgleich“ wechseln` goes on
there, and the file left behind stays. a podcast called otherwise on two
devices takes the name in the file.
kessler keeps `kessler-sync.json` in it, and its own book of what
changed when in `sync.toml` beside the settings. each station, podcast,
episode and song goes by the side that changed it last; one let go of stays gone (for
180 days the file remembers it). an episode is told by the address of its
sound; a place is noted once it rests, not every second of playing. it looks
at the start, whenever the window comes to the front, and a few seconds after
anything changed here or in the file; `abgleichen` looks now and says when it
last did — `datei nicht lesbar` for a file it cannot read (left as it is),
`neuere version nötig` for one written by a newer kessler; one far larger
than any sync file is not read either. what the file says is held to what can
be: a time more than a day ahead counts as a day ahead, one before 1970 and a
place past a week are left out, of addresses only `http` and `https` are
taken, and pictures and pages from the file (a station's logo and home page,
a podcast's picture) only from out in the internet, never from the home
network (`localhost`, private numbers, names without a dot, `.local`,
`fritz.box` …). a station or a feed there stays: the station plays only when
chosen, and such a feed is read only when its podcast is opened, not with
all the others. no more than 2000 stations, 2000 podcasts, 20000 episodes
and 5000 songs are read from it, and no text longer than 1000 characters.
`ordner vergessen`
stops it; the file stays. the first look takes everything kept here as new,
so nothing of it goes; the order of the stations is this computer's then. the
format and the rules: `docs/sync.md`.

when kessler on the iphone (unreleased) asks for it (there: menü → musik →
künstler:innen → quelle: aus kessler desktop), each look also lays what is known here
about the artists beside the file, in a folder `künstler`: the texts, facts,
similar artists, links, your own notes and the square pictures — your own
collection, copied only to your own devices, the phone shows it and hands
nothing on. written only when something about the artists changed; once the
phone no longer asks, the folder goes again. the phone only ever reads it,
and takes nothing from it but text and pictures.

with a folder chosen (over wi-fi: or an iphone paired), the right-click menu
of a track, a record or an artist has `aufs iphone`; through the folder, the
files are copied into `zum iphone/<artist>/<record>/` in that folder, the record's picture with them, and kessler on the iphone (unreleased)
takes them into its own library at its next look — where they play without
the network — and empties the folder again. what the iphone does not play
(ogg vorbis, wma) stays behind, and the note at the foot says how much; a
file already waiting there is not copied twice.

`musik aufs iphone` → `weg` in the menu chooses how: `ordner`, as above, or `wlan (beta)`; what is written under it is about the one chosen. over wi-fi nothing is copied: the tracks are set out where they are,
and while any wait (and for 20 seconds after), kessler offers them on the
home network by bonjour (`_kessler._tcp`, `v=3`); kessler on the iphone (unreleased), open
on the same wi-fi with menu → musik → `im wlan` on, fetches them straight
into its own library and says when it has each one. then the service is off
again. it answers only addresses of the local network, and only over tls 1.3
with `kessler/3` — anything else on the port gets no word. the announcement
names nothing of this computer.

the iphone knows this computer by its identity: a p-256 key and a
certificate it signed itself (`CN=kessler`, nothing else), made once and kept
in `wlan-identity.json` beside the settings, readable by this user alone and
never in the sync folder. the iphone checks the sha-256 of its public key,
the fingerprint; `dieser mac` shows its first eight hex digits (`9cc7 9a61`)
to recognize it by. `neue identität` makes a new one — the first click says
`sicher? noch einmal klicken`, the second does it: every paired iphone lets
go, and the old fingerprint leaves the sync folder's key file.

the iphone shows who it is with a key, one of two:

- the key in `kessler-wlan.json` beside the sync file —
  `{"format":2,"key":…,"macs":[…]}`, made by kessler here when this way is on
  and there is none, its key never changed, so several computers share one,
  and carried to the iphone by the folder itself. each computer adds its own
  fingerprint to `macs` and leaves the others (16 at most); a file of the
  first format becomes one of the second, its key kept.
- pairing, without a sync folder: `iphone koppeln…` opens a window for two
  minutes (`noch 1:52`); on the iphone, menu → musik → `im wlan` → `mit einem computer koppeln`. once the iphone has said its part, the menu asks `welche zahl
  zeigt „<name>“?` and shows three numbers, its own and two others; tap the one
  the iphone shows, or `keine passt`. the right one: `angenommen — jetzt am
  iphone koppeln`; confirmed there, `„<name>“ ist gekoppelt` and the window
  closes. a wrong number says `andere zahl — abgebrochen`. one iphone at a
  time: another that asks meanwhile is turned away, and the window warns
  `vorsicht: noch ein gerät wollte koppeln`. three attempts that come to
  nothing close it (`fenster zu: drei versuche`), as does the time
  (`fenster zu: zeit um`); `abbrechen` closes it at once. each paired iphone
  has a secret of its own, kept in `wlan-iphones.json` beside the settings
  (this user alone); `gekoppelte iphones` lists them with the day, and
  `entkoppeln` lets one go — the iphone then lets go of this computer too.

every request is signed with the iphone's key and a number used once; one
that fits no key known here, or comes a second time, gets nothing but `401`.
the list comes signed with the same key, with a sha-256 of each file. without
a sync folder and with no iphone paired the menu says `ordner oder kopplung
nötig`; `schlüssel nicht lesbar` or `neuere version nötig` for a key file it
cannot use. the music need not lie in the sync folder. the first time, macos
asks whether kessler may accept connections. tracks wait only while kessler
is open; `wartet` shows how many, and a click takes them all back. the rules
are in `docs/sync.md`.

either way a track is sent only once while it stays the same: each file goes
with a mark — the same file here, whatever its tags say, and its size and
time of change — and the iphone says in the sync file what it holds. what it
holds the same is not sent again (`schon auf dem iphone`); a track whose tags
were edited goes again, and on the iphone it takes the old version's place,
also when its artist or record was renamed and it lands elsewhere.

`einstellungen zurücksetzen`, the last part of `allgemein`, under a heading of
its own: `alle einstellungen` · `zurücksetzen` sets every setting of the menu back to how
kessler first opens — appearance, columns and their widths, pictures,
typeface, the views' settings. the music's folders, last.fm, the ipod, the
player and the parts switched on above stay, and so does where the window
stands. the first click says `wirklich?` at the row's end; a second within
four seconds does it. the window shows it at once: a navigation item, a list or an order
that is not among the first settings goes, a chosen artist stays chosen.

### data

the menu's `daten` tab: what kessler keeps on this computer, by kind, counted
and weighed — `zusammen` at the top, then the library (its database and how
many tracks it holds), the covers, the lyrics, the queue; the podcasts
followed, the episodes fetched, the feeds, the places and marks, their
pictures; the stations and songs kept, what is known about stations, their
schedules, logos and covers, who was heard on them; what is known about
artists; and the listening history, the settings and what waits to be
scrobbled. it is weighed on a thread of its own when the menu opens, and
again after half a minute; nothing is deleted from here — what clears
something stays where it is known what it clears.

`gemerkte lieder` and `über künstler:innen` open in a sheet of their own,
as the listening history does (below): the songs kept from the radio, the
newest first, the title over who sings it, the station and the day; and
everyone kessler knows something about, under the register's letters, the
name over what they are, where from, when and in which style. a click on
either opens the artist's column on them.

`hörverlauf` (`[ui] history`, off until switched on): what was heard, each track, episode and
station once a day, with how long it sounded. something is noted only once it
has sounded 30 seconds that day, so a track skipped early is not; a year is
kept, 5000 entries at most. it lies in `hoerverlauf.toml` in kessler's data
folder, only on this computer: never in the sync, never sent anywhere.
`aufzeichnen` switches it on or off (what is there stays); `alles löschen`
empties it, after a second click within a few seconds. `ansehen` opens it in
a sheet over the window, the latest first, under `heute`, `gestern`, `diese woche`,
`diesen monat`, `älter`. every one of these sheets searches as the key
sheet does: typing searches straight away — every word in the title or the
line under it, accents folded, so `aan` finds `äänipää`. nothing is taken
out of the list: what answers is lit, the rest set back, and the list moves
to the first answer. escape empties the search, then goes back to the menu,
as `schliessen` does. a click on a track shows it in the library; on a
station plays it. an episode is only listed.

### screen saver

**menü → allgemein → bildschirmschoner**, on or off; only while it is on does `einstellungen` stand under it, with what it shows, and open its page: at its top the saver small, moving, drawn anew with every row changed; then `startet nach` and `jetzt zeigen`. only the rows that touch what it shows are there: the vectorscope has them all, the words of the song only `grösse`, a quiet picture none beyond `startet nach` and `zeigt`. `startet nach` (`[ui] saver_after`, minutes, 0 is off; turned on it starts at 5):
after 1, 5 or 20 minutes without a key, a click, a movement or the wheel,
the vectorscope comes up over the whole window as one figure, every register
nested inside the others, screened in the accent — more waves of each note
than the field draws, and a longer afterglow. what is playing stands under
it.

`wann` (`saver_silent`): `nur bei musik`, the default, comes only while
music plays and goes when it stops. `auch ohne musik` comes when nothing
plays too, and then draws vibrations of its own: three made-up tones two
registers apart, each a ring that turns from a line to a circle and back as
its right channel drifts against its left, each coming and going at its own
slow pace, so the nested rings never repeat. nothing is played — the tones
are numbers handed to the scope, not sound. `jetzt zeigen`, or the key `b`,
brings it up by hand either way; with nothing playing and `nur bei musik` it shows the
scope's still figure.

`zeigt` (`saver_picture`): `vektorskop`, the default; also the search
field's quiet pictures — `schlange`, `mandelbrot`, `leben`, `kugel` —
filling the window in coarse cells in the accent, 48 rows of them, moving on
the same ticks as in the field (four a second, one on the air) and drawn
only on those, also with nothing playing; `release note drawings`, felix's
drawings one after the other — the one under `über` from the start, then the
one at the head of each public release's notes, newest first — in the
receded accent, each standing 24 seconds and going over into the next, with
which release it is from in the bottom right-hand corner (`initial release`,
`release 1.5.354`), also with nothing playing; or `liedtext`, the words of the
song filling the window. timed words show the line being sung in the very
middle of the window (before the first line, the first, not yet colored),
in the accent, the four before and after it in the middle tone, fading
towards the edges; every line is the same size and weight, so only the
color changes as the song goes on. where the words carry moments of their
own (enhanced lrc, `<01:23.45>word`), the line being sung is colored word
by word as far as it has been sung, the rest of it in the ink; the lyrics
column shows such lines without the moments. words without moments stand a
page at a time, as many lines as fit, the page turning as the song goes on
(on the radio, the first page). `grösse` sets how big the words are (5, 7,
10 or 14 % of the window's height). a song without words says so in the
middle of the window instead, in the words' size: `lade liedtext …` while
they are being looked for, `kein liedtext gefunden`, or `ohne worte` for an
instrumental. the vectorscope is there only while nothing plays. the words
draw only when they change: when a line begins and when a page turns; and
while the saver is up the time under the title asks for no frames of its
own.

`farben` (`saver_colours`, 0–2): `akzent`, the default, draws every dot in
the scheme's accent. `wandernd` draws them in one color that wanders slowly
through the scheme's own — the accent, the ink, the receded accent, the middle
tone and a halftone's color where the scheme has one; any too close to the
ground are left out — holding each a few seconds and easing into the next.
`verlauf` uses two of them at once, half a round apart, as a gradient across
the figure that turns once in a minute and a half while both wander. a scheme
with few colors of its own wanders through few.

`grösse` (`saver_size`, 0–3): `klein`, `mittel` and `gross` take half, 70 %
and 86 % of the window's shorter side; `ganzes fenster` makes the figure as
big as the longer side, so it runs off every edge and fills the window.
`punkte` (`saver_dots`, 1–3 device pixels a dot), `nachleuchten`
(`saver_glow`, 0–2), `deckkraft` (`saver_strength`, 0–2), `raster` (`saver_dither_method`, its own screen, „geordnet" by default — an
error-diffusing screen reshuffles every dot each frame and shimmers). the
exposure follows the music: whatever is lit is brought to the chosen
strength and eased, so a quiet ambient piece draws as clearly as a loud
record. it runs at sixty frames a second while the window has focus, laid on
whole device pixels. the touch that ends it is used up by it; it never comes
while the search field is being typed in or a transfer is running.

### language

**menü → allgemein → sprache** (`[ui] language`): `system`, `deutsch`,
`english` or `日本語`. a fresh config follows the system — german on a german
locale, japanese on a japanese one, english everywhere else. the whole window is translated; the changelog
(`CHANGELOG.md`) and the command line stay german.

in japanese kessler is ケスラー — in the window's title and at the foot of
the menu — and the icon's k is a ケ, drawn from the bundled m plus 1 code
at its bold weight, since the window's own faces have no katakana. a word with no japanese
yet is said in english.

in the source every word the window says is written in german and wrapped:
`tr!("warteschlange")`, `tr!("noch {}", n)` (bare `{}` only, filled in turn).
the english lives in `src/lang/en/*.rs` and the japanese in
`src/lang/ja/*.rs`, both keyed by the german; the two tables must hold the
same words. a german word
with two meanings carries the second after a bar — `tr!("titel|name")` is
„titel" / „title", where `tr!("titel")` is „titel" / „tracks". words that
are also config values (column names, scheme names) are looked up where they
are shown, with `lang::t(..)`. tests read the source and fail on a `tr!` with
no english or no japanese, on an english with no german left to translate,
on a german given two englishes (or two japaneses) and on mismatched `{}`.

### size

**menü → darstellung → grösse** (`[ui] zoom`): the whole window, bigger or
smaller than the system makes it — a rule with a notch for each of 75 %, 80
%, 90 %, `wie das system`, 110 %, 125 %, 150 % and 175 %. pull it to a
notch; the window takes the new size when you let go. `cmd` + `+` and `cmd`
+ `−` (`ctrl` on linux) go a notch up or down from the keyboard, `cmd` + `0`
back to the system's size. the change is made behind a blink: the window
fades to its ground in 60 ms, takes the new size there, and fades back in
over 140 ms, so the faces being laid out afresh and the grid's jump are not
seen. the config keeps the factor (`1.0` is the system's size); any value to
2 written there by hand is taken, and anything else is the system's. for the
machine whose system gets it wrong: a small laptop under x11 with no scale
set has one worked out from the panel's millimeters, and kessler comes out
half again as big as everything else.

### frame rate

**menü → allgemein → sparsam → bilder je sekunde** (`[ui] frame_cap`): the most frames a second the window draws — `höchstens 30`, `60`, or `wie
der bildschirm` (`0`, the default), as many as the screen shows. a mac with
a 120 hz screen otherwise draws every move of the pointer twice as often as
anybody can follow. nothing the hand does is lost: what came in meanwhile is
taken by the next frame. the scope and the clock ask for fewer frames than
this anyway and are not slowed.

on a mac a frame waits for the screen behind at most one other, so what the
hand does is shown a refresh sooner (some 8 ms at 120 hz).

with `wie der bildschirm` there is still a ceiling of 125 frames a second,
above every screen, and of 60 while the window is in the back: a window
behind others or on another desktop is not always held to the screen's
refresh, and an animation could then be drawn far more often than anybody
sees.

with nothing playing and the pointer still, the window draws nothing at all
— resting on a row included, unless its title is too long and runs along.

### color schemes

a change of colors — another scheme, light to dark, the ipod's shelf —
fades over a quarter of a second rather than snapping, so going dark in a dim
room is not a flash.

**color on the plates and in the heads**: every scheme shows its color
behind the words — the marked row, the search field, the rule and the hover
each take a color at the lightness they had, a gray plate the hue of the
scheme's most colorful plate or of its accent — and in the columns' heads,
which take a color of their own, as dark as the second tone, so they stand
apart from the lists (a scheme that names its heads' color keeps it). the
words keep the scheme's own tones. the search field is the exception: it
takes the ground's hue, halfway to the ground's lightness, nearly without
color, so it does not read as a button. the key is no longer read.

every scheme is held to three measures, as wcag reckons contrast: the marked
row's plate at least 1.4:1 against the ground (it goes further towards the
ink where the scheme's marker sits on the ground's own lightness), the third
tone at least 2.2:1 against the ground, and whatever is small on the marked
plate — a track's number, `flac`, its length, the playing row's receded
accent — at least 3:1 against the plate: such a word keeps its hue and is
made only as much lighter or darker as it must. `cargo test scheme_report --
--ignored --nocapture` prints the figures.

**every scheme as a film**: with `alt` held, `über` shows `farbschemen als
gif` and `farbschemen als mp4`; `alt` + `shift` + `g` and `alt` + `shift` +
`m` do the same from anywhere. the menu closes, and the view as it stands is
shown in every scheme in turn — each light, then dark, then the next — with
its name and half in the status line, without the usual fade. each is caught
as it stands and one file goes to the desktop, or the home folder where
there is none: `kessler-farbschemen-<date>.gif` or `.mp4`, 0.8 seconds a
picture. the gif is at most 1280 pixels wide and goes round for ever; the
mp4 keeps the window's own size (up to 2880 pixels) and every color, made
by ffmpeg in h.264 (`crf` 16), and needs ffmpeg — without it kessler says so
before it starts. the mp4's pictures go to a temporary folder as they are
caught, so memory stays small. `esc`, or the same keys again, stops it; the
keyboard does nothing else meanwhile. your own scheme is in it only while it
is the one in use. the scheme you had comes back after, and the config is
never touched.

**menü → darstellung** is in parts, each under a heading: `ansicht` (size, colors, light or dark, the pages `bilder`, `schrift` and `icon`), `navigationsdarstellung` (where the navigation items stand), `bewegung` (`alle spalten nebeneinander`, `ansichten überblenden`, `kleine köpfe`), `leiste oben` (the page `suchfeld`, and with `einstellungen` the page of the line itself), `leiste unten` and, on a mac, `symbol in der menüleiste` (on linux `symbol in der systemleiste`). two rows are the colors: `farbschema` opens the page with every scheme (`[ui]
ground`), and `hell, dunkel` whether it is light, dark or `system` (`[ui]
brightness`) — every scheme comes in a light and a dark half. under `system`
the half follows the operating system and switches while the window is open
when you switch the system. on linux the window system does not pass that on, so kessler asks the desktop
portal (`org.freedesktop.appearance color-scheme`), and gnome's `gsettings`
where there is none. `shift` + `t` goes from the half that shows to the
other and fixes it there. `shift` + `f` goes on to the next scheme in the
menu's order, round again at the end (`alt` + `shift` + `f` goes back one),
in the half that shows — light stays light, dark stays dark; the status line
names it. the config keeps the half that is painted; one with no
`brightness` is read off the scheme — `systemfarben` becomes the native pair
(macos on a mac, gnome on linux) under `system`, any other name that half,
fixed.

`leisten` (`[ui] bars`; only while ⌥ is held, or while it is not
`einfarbig`) sets the ground the head of the window
stands on, as kessler on the iphone (unreleased) does: `einfarbig` (stored `wie die liste`:
the list's own, as always: the lists fade where they run out under it),
`leicht eingefärbt` (stored `leicht`, the tone a row has under the pointer) or
`deutlich eingefärbt` (stored `deutlich`, the marker's). set off, the
head is a band down to just above the columns' heads, what stands on it in
the same colors, the search field a window of the list's ground let into
the band, and the foot stays on
the list's ground; each thing it says — the library's figures, what the
status says, the clock — stands in a small field of the band's tone with
round corners, as the iphone sets what is under way at its foot. the band takes the scheme's own tones, not the colored plates of the
window, so it is the same color as kessler's head on the iphone. the lists run on under
the fields to the window's edge, the fields standing over them. the columns'
heads stand on the list's ground as always, and the lists fade in under
them as they do with `wie die liste`.

the settled schemes:
`macos`, built from the system's own values so the window sits in a mac
desktop rather than on it; `adwaita`, the same for gnome — adwaita's window
ground, its text at the opacities libadwaita sets labels at, and gnome's
blue; `yaru`, yaru as ubuntu paints it now — the same window grounds,
yaru's warmer gray text, ubuntu orange for what plays (darkened on the
light ground until it reads as words) and aubergine for the heads, the dark
half's icon on ubuntu's dark aubergine; `solarisiert`, `nord`, `dracula` and `sublime` — the schemes people
already read code in all day, the last being mariana, the one sublime text
opens with, with its caret's orange as the accent (nord's light half is its
snow storm, dracula's is alucard); and `altes lcd`, which comes from an
object rather than a screen: the gray of the panel and the ink on it. two
colors, no third; dark, the panel unlit. and `soulseek`, a homage: the
file-sharing client as it looked on windows 2000 — the gray of its buttons as
the ground, black text, the white of its lists behind the picked row and the
navy of its title bar as the accent, taken off a screenshot of it.

the list stands in groups, two columns side by side so all of them fit
without scrolling: **system** (macos, adwaita, yaru), **klassiker** (solarisiert,
nord, nord frost, dracula, sublime, soulseek), **geräte** (altes lcd,
hu karte, pc engine, fx, towns, pc 98, 68000), **eigene welten** (公園,
paysage d'hiver, カレー屋, runebending, rubrik, wilder mann, ochsenblut,
lehmgefach, rgb, zeitvogel, kleines rotes schülerbuch) and **selbst gemacht** (eigenes) — this last
only while `alt` (⌥) is held, or while it is the scheme in use. beside each name stand three small dots in its colors — what plays, the heads, the words — in the half the window shows, so a scheme can be told before it is tried. the two columns take half the width each; a name too long for its half is cut at its end. `shift` +
`f` leafs through them in that order (`theme::Theme::GROUPS`), past
`eigenes` unless it is in use.

schemes that were named after someone else's mark are named for what they
show instead: `altes lcd` (was ipod classic), `hu karte` (hu-card), `fx`
(pc-fx), `towns` (fm towns), `pc 98` (pc-98), `68000` (x68000), `カレー屋`
(coco壱番屋), `adwaita` (gnome) and `yaru` (ubuntu). a config with the old
name opens on the new one.

and louder ones, each with its other half made by turning its machine's
colors round. most come from machines that never left japan:

| scheme | from |
| --- | --- |
| `nord frost` | nord's frost blue as the ground, polar night on it, aurora's red |
| `hu karte` | (`hudson` and `hu-card` are read as it) hudson soft's blue, white on it, and the bee's yellow for the heads, the figures, the rule and what plays; by day the yellow paled as the ground and full behind the picked row, the logo's blue beside the names, a hucard's red for the heads |
| `pc engine` | the white console, navy words, and its colors in the words: the blue of its name beside them, the box's orange for heads, figures and the marker, the logo's red for what plays; dark on its navy |
| `fx` | white, and the faces of its cube in the words: the spiral's purple for the heads, pink beside the names, yellow figures and the yellow marker, blue for what plays |
| `pc 98` | the pc-9801 at night, kept apart from fx: navy, a blue white, and its sixteen colors in the words — cyan beside the names, green figures, yellow heads, magenta for what plays; light on a pale cyan |
| `68000` | sharp's black tower and the red of its x |
| `towns` | townsos: white windows, the pink title bar, the red menu bar |
| `公園` | a park in japan in autumn, with a shōwa playground's kitsch wet gravel, names in the yellow of the bar's joint, a tiled mint beside them, salmon figures, tangerine heads, the red bar as the marker, the covers in the yellow — the marked one in the blue of the pole; by day a warm gravel, green, salmon and the pole's blue for the heads|
| `カレー屋` | a curry house's sign: its yellow, paled as the ground, the curry's brown as the words, dark gold figures, curry-orange heads, a curry red for what plays; dark, the roux as the ground, rice-white words, golden rice beside them, terracotta figures, the sign's yellow for the heads|
| `runebending` | (the colorful `runebender` beside it is gone, as are `famicom`, `disk system` and `virtual boy` — a config naming one opens on `pc engine`) runebender the other way round, for the type: the grounds a quiet warm gray, everything behind the words a shade of it, and the color all in the words — names in ink, what stands beside them in the grid's green, the figures in its orange, what plays in the comb's violet, the column heads in a lilac of their own; dark, the toolbar's black with the green and orange lifted, pink for what plays and the comb's lilac for the heads|
| `rubrik` | rubrication, as old books were printed: black and red on a verdigris paper — names in black, what stands beside them in the rubricator's red, the figures in a slate blue-gray, what plays in blue, nothing behind the words but the paper a shade darker; dark, by lamplight, cream on a dark paper with a warmer red and a lighter blue|
| `wilder mann` | gruvbox's colors, every kind of thing in one of its own, so a head, a name, what stands beside it, a figure and what plays are told apart before they are read: column heads in yellow, names in gruvbox's cream, what stands beside them in blue, figures in gray, what plays in aqua; by day on gruvbox's light ground in its deeper colors. named after the „wilder mann", the brace figure of a hessian half-timbered house|
| `ochsenblut` | the same idea in the ox-blood red the timbers were painted: heads in red, what stands beside the names in orange, what plays in green, the marked row a dark red; by day on pale plaster|
| `lehmgefach` | the clay of the panels between the timbers: a cream ground, names in the timbers' dark, heads in burnt clay, what stands beside the names in moss green, figures in a dull violet, what plays in blue; by night the clay dark and every color lifted|
| `rgb` | only the colors whose channels are all full or off: white names on black, green beside them, cyan figures, magenta heads, red for what plays, pure blue behind the picked row, in the search field and in the rule (the hover a blue at half, the one exception). on white only blue, red and magenta read, with yellow, cyan and green behind the words. louder behind the words than the contrast test lets any other scheme be|
| `zeitvogel` | the bird that lives in time, from a toy's tile with a cuckoo clock printed on it, lime and lavender tiles round it: by day the lime, paled to a linden, as the ground, dark green words, the roof's teal beside the names, heads in coral, the lavender deepened for what plays, the lavender tile behind the picked row; by night the lavender darkened to a deep violet, the clock's green lightened beside the names, the roof's teal for the heads, the lavender lit up for what plays, the lime behind the picked row. no other scheme has either ground.|
| `kleines rotes schülerbuch` | after *das kleine rote schülerbuch* („the little red schoolbook“, 1969), a handbook that encouraged pupils to question school, its german edition written all in lower case: the cream of its pages as the ground, words in a black just short of black, and every picture screened in the cover's red rather than in the ink; what plays in a deeper red. by night the black as the ground, the page's cream as the words, the red lifted. |
| `eigenes` | one's own, made in the menu: under „farben" four colors — ground, text, accent, heads — each with three rules (lightness, colorfulness, hue, in oklab). the rest is worked out from them: the second and third tones step from the text towards the ground, the marker, search field, rule and hover step from the ground towards the text, the faint accent goes halfway to the ground. the other half turns every lightness over and keeps the hues. kept in `[ui] custom_colours` as a code like `k1-282828-ebdbb2-fb4934-fabd2f`; under the three rules, „hex" takes the color typed in (`#fb4934`, `fb4934` or `#f43`, enter takes it); a click on „code" copies it, „code einfügen…" takes somebody else's (with or without `k1`, `#` or spaces)|
| `paysage d'hiver` | gray and nothing else, after the band's page: black and the grays of snow at night, what plays in pure white; light, the static gray of its header with black words |

every one of them passes the same contrast test as the rest: where a
machine's own color could not carry text at 7:1, it was moved just far
enough that it could.

a fresh install opens on the native pair under `system`. a config file that
still names one of the schemes taken out (`papier`, `tinte`, `monokai`, `gruvbox`, `riso`, `blaupause`)
opens on `macos hell` or `macos dunkel`, whichever is the same brightness.

the macos schemes take their marker from the *unemphasized* selection color —
the quiet gray a list uses when its window is not frontmost — rather than the
loud accent blue, because that one is a fill and this design has none.

each is fitted to the same five roles rather than copied wholesale: one primary
value, one secondary, one tertiary, one accent, one marker. a test checks every
one of them for contrast — primary text at 7:1 against its ground, secondary at
3:1, the accent at 3.5:1 — so a scheme cannot be added that merely looks right
in the one screenshot it was picked from.

### columns

the track list shows the number, the title and the length. everything else —
`jahr`, `genre`, `wertung`, `plays`, `hinzugefügt`, `bitrate` — is off until
you switch it on under **menü → musik → titelliste**. a column you read past on every row
costs more than the fact it carries, unless you asked for it. `wertung` shows a
rating as stars, `★★★` for three, and is 64 points wide. `bitrate` shows the
file's bitrate in kbit/s, the bare figure (`320`, `1411`), and stays empty
where the scan could not tell; it sorts like every other column.

figures stand right-aligned, so their digits line up down the column —
except the track number, which starts the row and stands at its left edge,
under the cover with the records in the list, and the title follows it at
half the air the other columns keep. `schriftgrösse` under `länge` (`[ui]
small_length`) sets the length at the label's size, as the times beside
„gerade gehört" in the radio, its ink on the middle of the title's; `gross`
(the default) as big as the title. in the track list and in the one with the
records in it.

**fehlende nummern** under `nr` (`[ui] stand_in_numbers`) says what a track whose
tags give no number shows there: `leer lassen` (the default) leaves the cell empty;
`ergänzen` counts the track's place as the rows stand, from 1 at the
top of its record where the list shows records, or of the whole list
otherwise, and shows that figure fainter than a number from the tags. it
follows the order: sorted another way, the figures change. it is only
shown — nothing is written to the file, its tags or the library.

a title too long for its room runs on over the empty left part of the column
after it, up to ten points before that column's own figures, and fades out
there. **lange titel** at the end of the column rows (`[ui] whole_titles`)
sets it `eine zeile` (the default, as just said) or `ganz`, as on the
iphone (unreleased): a long title goes on under itself within the title's room, on as
many lines as it takes, and its row grows with it; the number, the length
and the marks stay on its first line. only in the track list, with or
without the records in it.

without the albums in the track list, the list says where one record ends
and the next begins whenever it holds more than one in the shelf's own order
(`nr ↓`): a small head over each — the album's name, and its artist where no
one artist is chosen — in the label face and the facts' color, as the
podcasts' `heute` and `diese woche` stand over theirs, with the air before
it that the combined view keeps between records. not under `zuletzt hinzugefügt`, where a
record's tracks stand as they came, and not once the list is sorted by
another column.

only the columns actually shown can be sorted by. there is no hidden sort
order, and no head offering to sort by something you cannot see.

**too many for the width**: the title keeps at least 140 points, and the
columns that would take it are left out, in this order: `genre`, `bitrate`,
`album`, `hinzugefügt`, `plays`, `wertung`, `jahr`, `länge`, `nr`. they stay switched
on and come back as the column grows.

**the cursor** in the track list is only marked while the list has the keys:
looking at an artist or an album, its first track does not stand there in
bold as if it had been chosen. tracks picked by hand — a run, a record by its
heading, a second one with `cmd` — stay marked wherever the keys are.

**what format a file is** is said beside its title, small and quiet, and only
when there is something to say: `flac`, `wav`, `aiff`. the ordinary lossy ones
stay silent — `mp3` beside nine hundred titles is a column of noise that says
only "this is a music library", while `flac` beside one of them answers the
question you actually have. it is the big file, the good copy, and the one no
ipod will play, so when the same record is on the disk twice the mark says at
a glance which row is which.

read off the extension, because that is all there is to read: a `.m4a` may
hold apple lossless or plain aac and the name does not say, so it stays quiet
rather than guessing. the mark's room comes off the title's on every row,
whether or not it is used, so the columns to its right do not step sideways as
you scroll past a lossless file.

the artists column can carry a track count per artist — **menü → musik →
titelzahl bei interpreten**. it is off by default: a figure you look for now
and then does not earn a place you read past on every row.

the top line holds the search field on the left and, on the right, `vol`, the
view switch, the device when one is plugged in, and `menü`. under it, what is
playing, with the time at the far right, and under that the progress rule.

the transport stands in the top line beside `vol`: back, play, on, repeat,
shuffle. while a station plays, back and on are not shown — stations are
changed from the list, or with the keys — and play stands where on stood,
its word moved on so it stands as far from `vol` as everything else on the
line stands apart — measured on the wider of `play` and `pause`, so the key
does not move when it changes its word. the keys stand in two groups: back,
play and on, and repeat and shuffle a little way off, as far from on as one
control on the line stands from the next. when repeat and shuffle stand over
the queue (`modes_in_queue`), they stay there while a station plays. the
marks are muto's, whatever face the window is set in: its arrows skip,
and its own signs repeat, repeat one track and shuffle, the same signs as
under `zeichen`, every one of them at the one size, the signs' own. only
where muto did not come along are they the chosen
face's: `←` and `→` skip, `uni21BB.alt` — a
face's second drawing of `↻`, two arrows going round — repeats, `①` when
it is one track rather than the queue, and last, `⇵` turned on its side
(`⇆`) shuffles. no character reaches that second drawing and egui has no
stylistic sets, so the marks are read out of the font file by glyph name and
filled here, a step above the label size, so that their stems are the words'
stems (`src/gui/glyphs.rs`). a face without them gets lines
drawn at the same weight instead. on is the ink, off is faint (on was the accent and off
the ink before).

the keys are set the way the header's own controls are: a mark on the ground,
the faint plate behind it only under the pointer, and the ink for what is on.
the play key is a word rather than a glyph, and it says what pressing it will
do: `pause`, lit in the accent while the music plays, and `play` in the ink
while it is held or nothing has started. it is as wide as the longer of the
two, so nothing beside it moves when it changes its word. (the keys alone made
more sense.)

the menu stands on the window's own grid: its top edge where the column
heads begin, its right edge where their rows end, its rows on the same pitch
as a list row at its roomiest. it scrolls when it outgrows the window, and
dims the list behind it with black rather than with the scheme's own ground
— veiling a light scheme with its own light ground would brighten the list
rather than step it back. the veil alone says that the sheet is in front of
the list — a drop shadow would not suit the window's terminal plainness —
and so does the key sheet `?` shows. that sheet stands in the middle of the window as
the menu does, and has `schliessen` in its top right-hand corner as the menu
has. its keys stand on small plates, the figures and tall letters in their
middle, as much air above as below (the plate kept room for the tails of g
and p, and they stood high in it). what is the same in the music, the radio
and the podcasts — moving, picking, the views, the search — stands once,
under `bewegen`, `ansichten` and `suchen`; under `radio` and `podcasts` only
what is theirs alone. its search field, `tippen zum suchen`, stands on the
search field's own ground, as tall and with the same air as the masthead's.
the menu a right-click opens keeps its shadow — nothing is veiled behind it,
and without one it would melt into the list it stands on. with last.fm
connected, a track's menu — in the track list, the queue, a list — ends in
`bei last.fm lieben`. a column divider under the pointer shows the system's
column-resize cursor for as long as the pointer stays. menu → musik →
künstler:innen → `anzahl oben rechts` (`[ui] artist_total`, off by default)
writes how many artists there are at the head of their column; the figure
does nothing and does not light under the pointer. in the radio and the
podcasts what a row offers under the pointer goes while the list is
scrolled, as the hover does. a feed is given up only when nothing has come
for twenty seconds, three minutes at most, and `bilder` · `neu laden` takes the
picture the feed names now.

in a window wide enough for two columns it takes two: everything that *does*
something on the left, and everything that is there to be *looked up* on the
right — the keys, the version, what changed. otherwise the same rows in one
column, in the same order.

the left-hand column is ordered the way the window is: after `bibliothek`,
`darstellung` (language, size, colors, typeface, and on a mac the menu
bar's symbol), `leiste oben` (what stands in the line along the top: `was
läuft`, `wiederholen, mischen`), which are
about the whole of it, come the three columns of the window itself, in the
order they stand in — `künstler:innen`, `alben`, `titelliste` — each holding
the settings that change that one column and nothing else. a heading saying
`spalten` alone left it to the reader to work out which of the window's
columns had columns of its own. with the albums in the track list (`mit
titelliste kombiniert`) there is no track list of its own: its columns are
set under `alben`, set in under the view, and `titelliste` is not there.

**idtags ergänzen** is the menu's section for filling in what the files do
not say: `cover` → `in den dateien suchen` (look again for pictures beside
the music, for the records that had none last time) and the years and genres
from musicbrainz below. a cover from the cover sources is asked for one
record at a time, `cover suchen…` on its right-click; most look for a cover
now and then, not for all of them at once.

**years from musicbrainz.** menu → idtags ergänzen → `jahre` → `fehlende suchen…`
goes through every record that has no year and asks musicbrainz for the date
it first came out — the record's own year, not a reissue's. an answer is only
taken when it is plainly about the same record: title and artist match once
case, accents and punctuation are set aside, and musicbrainz is at least 90 %
sure of its own match. then the year is written into the files' tags and read
back in, exactly as the tag editor does it. one question a second, as
musicbrainz asks of everybody; the row says how far it has got, and a click on
it stops. a year that is already there is never touched.

**genres from musicbrainz.** `genres` → `fehlende suchen…` does the same for
the records none of whose tracks has a genre: the record is found the same
way, then asked for its genres — musicbrainz's list of genres, not the tags
anybody may add — and the one most people gave is written, in musicbrainz's
own small letters. two questions a record, a second apart. only one of the
two runs at a time; the other row waits.

the order each column was left in — the artists, the records, the track list
— is kept in the settings, so the window opens the way it was closed.

playback runs from one track into the next without a gap: the next file is
decoded and laid behind the one playing, so the hand-over happens inside the
sound card's own queue. for mp3, flac and wav that is the whole of it. aac
files carry a little silence at both ends that the encoder could not avoid,
and a note of how much; kessler reads the note — itunes' `iTunSMPB`, or the
track's edit list — and cuts it off, so two halves of one piece meet sample
for sample. menu → `lückenlos` turns the hand-over off.

on a mac, when the sound would go on out of the built-in speakers because
the headphones are gone — airpods taken out or put in their case, a
bluetooth set switched off, a cable pulled from the jack — kessler pauses,
as a phone does, whatever plays: a track, a station or an episode. switching
the output to the speakers by hand counts too; going the other way, onto
headphones, changes nothing. menu → allgemein → wiedergabe → `pause ohne kopfhörer`
(`[ui] pause_unplugged`, on by default) turns it off; the row is there only
on a mac.

every file is **read ahead**: decoded on a thread of its own about three
seconds before it is heard, so the sound card only ever takes finished
samples from a store. a machine busy with something else — rendering, an
image being generated, memory paging to disk — then costs some of that
store, not a gap in the music.

**leveling.** menu → allgemein → wiedergabe → `lautstärke angleichen`: `aus`, `pro
titel` (every track equally loud — for shuffle) or `pro album` (every record
equally loud, its tracks as they were mixed). it is replaygain 2.0, as
foobar2000 and swinsian use it: a file's own replaygain tags are taken as
they are; everything else is decoded once and measured the way ebu r 128
does — k-weighted, 400 ms blocks, gated — and brought to −18 lufs, never
turned up past its peak. a record's figure comes from its tracks weighted by
length. the answers are kept in the database, so each file is measured once,
and again only when the file changes. while leveling is on, new music is
measured in the background after every scan; the status line and the row
under the setting count while it runs, and a click on the row stops it.
up to four records are measured at once, half as many as the machine has
cores; while music plays only
one goes on, slowly, so the sound never waits for the disk.
switching between the three is heard at once, mid-track.

there is no permanent strip of key hints along the bottom: those are worth
reading twice and then never again. `m` opens a menu instead, which holds the
library folders, a rescan, the color scheme, the columns, gapless playback,
last.fm, the full key list and the version. the track and album counts live
there too, rather than on a line you read past all day.

what the menu does **not** hold is a row for every fact about the program. the
typeface, the fallback face, whether audio is available and whether the media
keys are in the build are all answers that never change and are nearly always
the same one — so each of those rows appears only when the answer is the other
one: no `fonts` folder, no fallback face, no output device, no media keys. a
line that always reads the same is a line nobody reads.

keys: `j k h l` or the arrow keys to move, `Enter` to play, `Space` to
pause, `n`/`p` to skip, `Shift`+`←`/`→` (or `Shift`+`h`/`l`) to seek ten
seconds, `u` for the lists (`w` swaps the queue back), `Shift+T` for light
or dark, `m` for the menu, `q` to close. menu → allgemein → `tasten` shows
all of them, as `?` does. `[ui] ground` sets the default ground. über also
has the project on github a click away, and thanks mattis, matthias, leo,
niklas and rade (matthias). under them, `gehört`: how long kessler has
played, all told, and in brackets after it, in the smaller size, the music,
the radio and the podcasts as bare numbers in the same unit — `312 std
(musik 280, radio 20, podcast 12)`, minutes under an hour. where the row
cannot hold it, the three are set in under it, a row each (in the content
size in brackets before, which ran off the row). under the pointer the total
says `auf null setzen`: a first click asks `sicher? noch einmal klicken`, a
second within five seconds sets all three to nought. each is counted while
it really sounds, at most two seconds a frame, and kept in `gehoert.toml`
beside the settings every minute and on closing. the music from before the
count began is taken, once, from the library: every track's plays times its
length; the radio and the podcasts count from then on. where the build has
muto, über names it too, `muto — eine schrift von rade matic`, one line; a
click opens radematic.com. `neue version` asks github, when clicked,
for the newest release and compares its number with the one built: `das ist
die neueste`, or `1.4.140 ist da — öffnen`, which opens the release's page —
on a mac the signed and notarized disk image instead, from the release
`mac` (the version's own release has only what is built for linux);
nothing is downloaded by kessler itself. where github does not show the releases, the row
says `nicht zu sehen` (`KESSLER_UPDATE_ENDPOINT` for a stand-in). set in
under it, `beim start nachsehen` (`[ui] update_on_start`, off) asks at every
start as well; a newer one is then said at the foot for a while, `kessler
1.5.310 ist da — menü → allgemein → neue version`, and nothing is said when
there is none or no answer. it names the
developer, `entwickler` → `windpark soft`; a click opens its page,
windparkbooks.de/soft. it folds out `lizenzen`: first
kessler's own, `gpl-3.0` (gnu general public license, version 3 or later; a
click opens it — see `LICENSE`), then felix's drawings under their own
terms, cc by-nc-nd 4.0 (see `LICENSE-drawing.md`; it is a quotation,
ascribed to people of the hfg ulm or of the bauhaus), the faces egui carries
itself (ubuntu light under the ubuntu font licence, hack and a few icons
under mit), the faces kessler carries (asap and m plus 1 code
under the sil open font license 1.1, muto only within kessler — a click
shows a face's license file), misaki (free, num kadoma), symphonia
(mpl-2.0), sqlite (public domain) and the rest of the rust libraries (mit,
apache-2.0, bsd, zlib).

the head of the queue counts what is still to come. under the pointer its name
turns into `schliessen`, which puts the queue away like every other column
(`w` brings it back), and the count into `leeren`, a word of its own at the
right: a click there empties the queue. every word in a head that does
something wears the same light plate under the pointer and stands in the ink.
both words come up, faint and without a plate, as soon as the pointer is
anywhere on the head; only the one under the pointer lights, and only a click
on `schliessen` itself closes the column — a click beside it does nothing. the panels with
`schliessen` at the right of their head — the transfer, the tag editor, a
question — close only from that word too.

closed is closed: a column that took another's place does not bring it back.
where the queue, the lists and the rest share one column, closing any of them
leaves the room to the others, and `w` or `u` opens the queue or the lists
again; so in the podcasts. where the queue has a column of its own it stays.
only the ipod's column is there again once what lay over it is closed: it
belongs to its view, and a transfer may be under way in it. while one is, `w`
and `u` leave it the shared column, and the status line says that it is still
running. nothing is taken out of the queue by this.

**`wechseln`** comes up at the right of the head of every column that takes
turns with others — the queue, the lists, `informationen`, `gemerkte lieder`,
`liedtext`, `andere künstler:innen`, `equalizer`, `log`; before `leeren`, where
a head has that. a click lists what can stand there, in the place of the
column's contents: the arrow is at what is there now, and at each row's end
stands the key that opens it. a click on a row puts that column there; on
`wechseln` again, beside the column, or `esc`, the contents are back. `shift` +
`w` does the same by the keyboard: of two such columns in the one the keyboard
is in, else in the right one; with none open it opens one for it, and `esc`
closes it again. only what the view has is listed; where the queue has a column
of its own, it takes turns with the lists, and the rest among themselves. with
a column for everything open (`[ui] all_columns`) the side has no `wechseln`:
nothing there takes another's place. nor has the ipod's column, nor a head too
narrow for the word.

**a double-click never empties the queue.** a track, a record (in the album
column or as a heading in the track list), a name, `alle alben`, `zuletzt hinzugefügt` or a
list: whatever is double-clicked — or chosen with `enter` — goes on at the
end of the queue and plays from its first track, and the column scrolls down
to it. what was queued before stays where it was, above what is playing;
tracks that had not had their turn yet can be dragged back down below it.

the menu marks things the way the window does: in a list one under the other (the color schemes, `raster`) the one in use has the arrow, side by side it is underlined, and a switch that is on
says `an` in bold — under either plate as well, as a chosen row is in the
columns (before, the one in use had the arrow the playing track has and both
were in the accent). a row that hangs off the one above it is set in by a
step, as an opened list is: `beim start einlesen` under `einlesen`, `dabei`
and `und an music.app` under `musik`, whatever belongs to the view under `ansicht`, `flac umwandeln` under `überspielen`. under `über`, its rows are followed by
the motto, centered in the column, — „»warum großschreiben, wenn man nicht
groß sprechen kann?«", the reason everything here is lower case, a quotation
ascribed to people of the hfg ulm or of the bauhaus — and the room the
taller tabs leave holds a drawing by felix h-w, as large as fits, at the
foot of the column, its face in the middle of it, in the receded accent, as
every drawing; with `lizenzen` folded out it keeps that size and goes on
under the list (`src/gui/drawing.png`, made from the scan by
`bundle/make-drawing.py`).

### last.fm

menu → allgemein → last.fm → `konto` → `verbinden…`; with no key yet it asks for one
first. scrobbling needs an api account of your own, which last.fm hands out
to anyone with a login in a minute — `bei last.fm beantragen…`, under the two
fields, opens the page. with a key and no account the section is `verbinden…`
and, set in under it, `schlüssel` → `ändern…`. paste the *api key* and the
*shared secret* into the two fields (tab between them; what is pasted around
them, a label or a line break, is dropped), press enter, and agree in the
browser that opens. from then on kessler scrobbles, says what is playing if
you want it to, and asks last.fm for covers and artists too.
`kessler lastfm setup --key … --secret …` does the same from a terminal.

connected, the section names the account and offers three rows under it:
`profil im browser…` opens its page on last.fm, `anderes konto verbinden…`
signs it out and starts connecting again — last.fm asks the browser who is
logged in there, so sign in with the other account on the page that opens —
and `abmelden` forgets the session. the key and the secret stay, and
scrobbles still waiting to be sent go out with whichever account is
connected next. below them, `„läuft gerade“ senden` (`[lastfm] now_playing`,
on by default) tells last.fm what is playing as it starts, so the profile
shows it live; it takes effect at the next start. while scrobbles wait to be
sent, `wartend` says how many.

### the radio

switched on under allgemein (`radio`; the tab), the masthead has the word
`radio` beside `ipod` — in the switch `musik radio ipod` next to `menü`,
which chooses what the columns read: `musik` always, `radio` once it is
switched on, `ipod` while one is plugged in; with only one of them on there
is nothing to choose and no switch — but that one's word stands there,
underlined, for two and a half seconds after arriving in it (the window
opening, a view switched off, `c` and a digit, a view switched on from
everything off) and then fades; under the pointer it comes back. under
`super kompakt` its room closes after it, so the volume and the rest of the
line move over into it, and the word stays away until the view changes. the search
field names what it looks for in every view (see the radio's). all the words
stand alike, in the second tone and the regular cut, each as wide as it is,
18 points apart; the one open is underlined by a line as heavy as the face's
strokes, a little lower than an underline usually sits, its ends only just
rounded (in muto heavier, a point and a half
lower, its ends square), and the line wanders to the word chosen over 0.26
seconds — only then: drawing the window narrower moves it with the words, at
once. under the pointer a word is in the ink, the others on a plate, the one
open without. an ipod plugged
in stands in the accent for 2.5 seconds, fading back, so it is not missed.
while tracks are carried from the library `ipod` widens into a place to put
them down, tinted with the accent and more so under them. this is the only
way. in „super kompakt" the shut search field is as wide as `stationen
suchen` in every view once the radio is offered, so switching does not move
the line. the menu's trigger at the top right is three dots, its plate only
under the pointer, square and as tall as a control's plate. where the
trigger stands up in the band — „kompakt" and a narrow window on a mac — the
switch stands there too, just left of it, rather than on the line below.
every control in the window (the search field's word, the offers in column
heads, links, the device column's commands, the words at the end of a row,
the column arrows, `menü`) keeps the rule the masthead has; news keeps the
accent. every control in the masthead keeps one rule: at rest in the
scheme's second tone, as `menü` and `vol` are, under the pointer in the ink
on its plate, and on — playing, lit, chosen — in the accent; so `←`, `play`,
`→`, repeat and shuffle (no longer faint when off), and the switch with its
marks between the words. `strich` and `punkt` are `trenner` with a `|` or a
`·` between the words instead of the `/`. (a config naming one reads as
`trenner`.) tracks carried from the library still open `ipod` as a place to
put them down. a click turns the columns over to the radio: the stations
where the artists stand, and under them, in the same column, `über den
sender`; then `gerade gehört`; then whatever
of the side is open — `i` for `informationen` (only while the station names
an artist), `y` for the lyrics, `t` for the log. the albums and the queue
have nothing to say about a station and wait behind it as they were; `w`
does nothing while the radio is open, and `u` opens the songs kept. the column of stations stays as the
artists' does, without `schliessen`; `musik` in the switch gives the library
back, `ipod` the device. in a narrow window the stations, the station and
what was heard share one column. a click on a station opens its page, as on
the phone, and plays nothing yet; `abspielen` there plays it, and so do a
double click and `enter`. `↑` `↓` move among the stations, the page going
along, and `enter` plays one, as in any column. the tab `radio` is in parts, each under a
heading: `navigationselemente` (the rows over the stations, below), `ansicht`
(`register`, `senderseite`), `suche` (`angaben bei
treffern`, and the directory it searches), `bilder` (`logos der sender laden`,
`[ui] radio_logos`, on; `cover des titels suchen`, `[ui] radio_song_covers`,
on, see below), `gemerkte sender` (in and out, below, and with ⌥ held
`beispielsender` · `hinzufügen`), and, with last.fm connected, `last.fm` with
the two rows below. switched off, a station on the
air stops. the stations kept are there — none to begin with: the list starts
empty and says how to fill it, `noch keine stationen — oben im suchfeld
einen namen suchen oder eine stream-adresse einfügen`, and the column beside
says `nichts ausgewählt`. `beispielsender hinzufügen` puts five examples in
at the next opening (`radio.toml`'s `examples`): nts 1 and nts 2, montez
press radio, kzsu stanford and cashmere radio (kept where it was taken in
already). all but nts are looked up in the directory (their streams'
addresses are the directory's to know), at every opening and whenever a
search gets an answer, until they are found. `vergessen` takes any of them
out, and it stays out: `radio.toml` remembers in `offered` which were
offered already.

**the rows over the stations.** as over the artists, a few rows stand over
the stations, each switched on or off under menu → radio → `navigationselemente`; all but
`gemerkte lieder` are off to begin with, and one with nothing behind it does
not stand there. a click or `enter` opens it in the stations' place; its
head (`zurück` under the pointer), `esc` or `←` goes a step back.

- `zuletzt gehört` (`[ui] radio_heard`): the stations tuned in to, kept or
  not, the last first, with the day and time; the last hundred are kept in
  `radio-tuned.toml` beside the config, once a station has answered.
- `länder` (`radio_lands`) and `genres` (`radio_genres`): the stations kept,
  by where they are and by what they play. the directory's tags are free
  words, so they are gathered into fourteen genres; a station may stand under
  several, and under `andere` where its tags name none.
- `gemerkte lieder` (`radio_songs`): the songs kept, which open in the place
  of `informationen`, as `u` does.
- `entdecken` (`radio_discover`): the directory to look through — its lands,
  each with how many stations it has, and the genres; each lists up to a
  hundred of its best-liked stations, offered as a search's are. asked only as
  a list opens, and kept while the radio is open. where the directory does
  not answer, `noch einmal` asks again. with no station kept this row stands
  there in any case.

while the radio is open the search field looks for stations rather than
music: once the typing stops, kessler asks [radio
browser](https://www.radio-browser.info), an open directory that needs no
key, and the column shows what came back (`radio · suche`). the stations
kept that the words are said of stand there at once, before all others,
`gemerkt`. what the directory found comes under them, best
first: kessler asks for a hundred and ranks them by how well the name
answers what was typed (all of it, its start, the start of one of its words)
together with how much the station is liked by the directory's own figures —
its votes and how often it was played over the last day (`clickcount`,
`clicktrend`), on a log scale, so a well-liked station beats a nameless copy
that happens to have the exact name. letters found only inside a word
(„montents" for „nts") come after all the rest. one name listed several
times is shown once, its best entry, and forty are shown. the search reads a
land out of what is typed — by its name or its adjective, in german, english
or japanese („jazz japan", „japanischer jazz", „日本のジャズ", „deutscher hip
hop", „south korea indie") — and then asks only for stations there; the
other words are looked for in the names and in the genres the directory's
users gave the stations, a genre counting a little below a word of the name.
a land alone lists its best-liked stations. the genres are english, so „ジャズ"
finds jazz only where a station's name says it. under the pointer a row
offers `merken` at its end, which keeps the station, or `vergessen` for one
already kept; a click anywhere else on the row opens its page, a double
click plays it — the pointer turns
into a hand over the word, as over every word at a row's end that does
something. stations that send hls are found and played too: the playlist's
best version of sound alone up to 320 kbit/s is taken (or its audio
rendition), and its pieces are fetched one after the other, a live one three
pieces behind its end and asked again as it grows. pieces in mpeg-ts are
taken apart to the aac or mp3 inside, plain aac or mp3 pieces go as they
are, and where a station puts what plays in id3 tags (in the pieces or
beside them) it shows as an icecast station's title does. encrypted pieces
and fragmented mp4 are not played yet: the station says so. that a station
comes as hls stands among its facts in the station's information, between
its format and its bitrate (`aac · hls · 128 kbit/s`), as the directory says
it or as its stream came; the lists of stations found leave it out.

beside each station found (and each like station) stands, small and set
solid rather than tracked, what the directory says of it: its first genre,
its land as two letters, its format (`mp3`, `aac`, `ogg` — at one bitrate aac
sounds a good deal better) and its bitrate in kbit/s. a station the
directory's last look found silent says `stumm` where its genre would stand,
its name faint as a played row's, and comes after every station that
answered, however well its name matches. menu → radio → suche → `angaben bei treffern` (`[ui]
radio_found`) sets them `rechts` (`"rechts"`, the default), small at
the row's end — „jazz · jp · aac 128", after `gemerkt` where it is kept — or
`in spalten` (`"spalten"`), each in a column of its own under the heads
`genre`, `land`, `format` and `kbit/s`, the figures flush right, and a
station kept in bold, so stations can be compared
down the list; where the column is too narrow for the name to keep 100
points, it falls back to the row's end. `aus` (`"aus"`) shows the name
alone. under the pointer the word that does something takes their place.
the stations kept show none of it.

**a station by its address.** typed or pasted into the search field, the
address of a stream (`https://…/live.mp3`) or of a `.pls` or `.m3u` naming
one is not looked for: it is the one station shown, to be played and kept
like any found one — for a station the directory does not have, or has
wrong. it is called after its server („stream.example.org") until its
stream says its own name as it begins (`icy-name`); then it takes that one,
in the list and in `radio.toml`.

**stations in and out.** menu → radio → `gemerkte sender` → `speichern` ·
`als m3u…` writes the stations kept to the desktop (the home folder where
there is none) as `kessler-stationen-<date>.m3u`, each with its name — any
player reads it, and it shows in the file manager. under it,
`hinzufügen` · `aus datei…` asks for an `.m3u` or a `.pls` and keeps
every station it names (`#EXTINF` or `TitleN=` for the name, else the
server), the ones kept already once; the status line says how many were new.

**about the station.** the column `sender` gives what is known of the
station: its land and language, its genres, its format and bitrate (the
stream's own once it plays, else the directory's), how many of the
directory's users voted for it, and — where the directory's last look found
it silent — `zuletzt stumm, laut verzeichnis`. **menü → radio → senderseite**
(`[ui] station_facts_below`) sets how: `angaben daneben` (the default) shows
its picture small, and beside it, centered on the picture's height, its name
in bold and those facts, small, as a record's name and facts stand beside its
cover; `angaben darunter` gives its name in the plain cut, outside what
scrolls, as an episode's title stands over its picture, then its picture, as
large as an episode's on its page, and the facts under it.

**one word for many, one for one.** the list is `stationen` — `stationen ·
suche`, `ähnliche stationen`, `stationen suchen`, `beispielsender` — and one
of them is a `sender`: the column about it, `der sender sagt …`.

a station has no length and nowhere to jump to: where the time would stand
there is a dot, and `live` after it. tuning in is one movement after the
other, each eased: a small ball comes up (half a second), pushes out to the
right into the little rule (0.9 s), a piece travels to and fro on it — at
least one turn of two seconds, and until the station is there — then the
rule draws in again (1.2 s), stays still a moment (0.5 s), and `live` fades
in beside the ball, which then stands still. with a square-ended face (muto)
it begins with a square instead of the ball, which pushes out into the
square rule and draws back in to the square; once the station is there, the
square rounds into the ball while `live` fades in. drawn out again for
another station, the ball squares off first. while the rule is at work the
line before it stays `<station> verbinde`, its dots going as everywhere
something is under way, and only when the station is there — as the ball
stands, or the square rounds into it — does it say what the station plays,
fading in with `live`. every change of the station's line cross-fades in
0.3 s, and the dot and `live` glide to their new place. paused, the rule draws in and
the ball shrinks away; with nothing on the air the radio view has no rule at
all. a station that answers at once, and a change to another, go
through it the same way. once the station plays, nothing in the rule moves,
and the window, which has no position to move along for a station, is drawn
only when the station says something new (every two seconds at most). `live` comes after the dot,
not first. tuning in to another station, the dot stays for the first second,
and only a station that takes longer gets the rule back. paused, the dot is
still and faint. pause lets go of the station (a stream held still only
falls behind the air), and play tunes in again. `←` and `→` (and the media
keys) go through the stations kept. playing a track from the library ends
the radio; the queue waits, unmarked, while a station plays.

a station is heard once two seconds of it have come in, and up to eight
seconds are kept ahead — what the station sends faster than it is heard, as
most do when they answer and after a wobble of the network. should the
network still let it run dry, kessler waits until two seconds are there
again before it goes on: a wobbly connection is heard as one pause, not as a
stutter.

a station whose connection goes quiet without being closed — the network
gone, a router asleep — is heard as silence, the window answers as ever, and
after fifteen seconds without a byte kessler tunes in again, a few times.

most stations say what they play: kessler asks for it the shoutcast/icecast
way (`Icy-MetaData: 1`) and takes the lines out of the stream before the
decoder sees them. the masthead then shows the title, the artist and, faint,
the station; a station that names its shows rather than songs shows the
show. `gerade gehört` lists what the station on the air has said, newest
first with the time it came (on 24 hours, the hour without a leading nought,
as every time kessler shows: „9:00“) (forty at most, forgotten when
another station plays); the artist stands small beside the title, and under it
where the two do not fit on one line. with the radio open, `informationen` follows the
artist playing now — when the station names one as „artist - title" — and a
click on an older line shows that artist instead until the next song comes.
a station that sends nothing of what it plays — many do not — says so under
`gerade gehört` (`der sender sagt nicht, was läuft`; with nothing on the
air, `es läuft gerade kein sender`, in `informationen` too), and the log
says it for each station when it answers.

the stations' column is headed `stationen` (`sender` heads the column beside
it). its head turns their order, as the artists' does (`[ui] radio_order`):
first the order they are dragged into, the one it begins in, with nothing
after the name; then a–z (↓), then z–a (↑); the order by hand is kept while
they stand by name.
in it, the stations kept can be dragged into another order: a line shows
where the one carried will go. next and previous, with a station on the air,
go through them in the column's order. `KESSLER_RADIO_BROWSER` points the directory elsewhere, for testing.

a kept station can be given a name and a picture of one's own, both from
the right-click menu: on its row in the stations, `umbenennen` writes its
name anew in the row itself, as a list's is (enter keeps it, escape or a
click elsewhere leaves it), and the name stays — in the lists, in
`radio.toml` and in the header — whatever the stream calls itself; on its
picture under `sender`, `bild wählen…` takes a picture from a file, copied
beside the settings (`radio-logos/own-<md5>`), in place of every other, and
`eigenes bild entfernen` lets go of it again.

a station's picture is otherwise the first of these that is at least 256
pixels a side, sharp enough for its page; where none is, the largest of
them: its own from the directory; a picture on its own page whose file
bears the station's name (its letters and figures, without what stands in
brackets after it: `JazzSakuraLogo2019.jpeg` for „jazz sakura" — a
network's page of all its channels names no icon for each), the largest of
them, kept under `radio-logos/named-<md5>`; the icon its own page names
(of the home-screen icons, the picture it shows when shared and its
favicons, the largest near enough to square, kept under
`radio-logos/site-largest-<md5>`); its wikipedia article's picture. a
picture smaller than its place is smoothed as a cover is, unless it is
screened.

`cover des titels suchen` (`[ui] radio_song_covers`, on): while a station
names the song it plays as „artist - title", its cover is looked up in the
itunes store's open search (the united states' store, then japan's) and
shown under `informationen` in the artist's place where the artist has no
picture of their own, for as long as the song plays; `sender` always shows
the station's own picture. only an answer by the artist named counts —
no picture rather than another artist's. each song is asked once; the
answer is kept under `radio-covers/<md5>`, an empty file for none. while nts plays, the show on now brings its own picture, shown in
the header's cover and under `informationen`.

the radio's columns share the row evenly, as the library's do. the gaps
between them are handles: drag one to widen the column on its left,
double-click it to share the row out evenly again (`[ui]
radio_stations_share`, `radio_side_share`). the row is: the
stations; what is known about the station; the program and what was heard;
the songs kept, while their column is open; and the side — `informationen`,
the lyrics or the log, taking turns as in the library, sliding in and out. the second and third stand while the radio is
open and share what the side leaves, alike unless the gap between them is
dragged (`[ui] radio_page_share`, the station's share, cleared by a double
click with the others). paused, the dot draws itself out to the little rule
again, and stays one while play tunes the station in anew. while a station is
tuned in, the line thickens to about half the dot as the piece travels, and
drawing in to the dot takes 1.1 seconds. `live` itself stands only while the
station plays: not while it is tuned in, nor paused; it fades in as the little
rule draws itself in to the dot, drawn along behind it.

`gerade gehört` has the newest at the top. in the radio view the library's
figures stay away from the foot, and while a station plays the foot says where
its song stands with last.fm, by the radio's rule: `last.fm zählt in 0:30` for
the first five seconds of a song, then nothing until it has been heard thirty
seconds, then `zählt beim nächsten lied` for five seconds, then nothing; the
song already under way when the station came on counts four minutes instead,
and `zählt nicht` is said for five seconds for one without an artist. paused,
the line goes, and the time paused is not counted as heard.
`entfernen` takes a station or a kept song out.

every `entfernen` at a row's end — a station, a kept song, a podcast
followed, an episode in the podcast queue or among the played — asks first:
the first click turns it into `wirklich?`, and only a second click within four
seconds takes it out; off the row, or after the four seconds, it is
`entfernen` again. keeping, following, `merken` do not ask.

an artist's column says when and on which station they
were last heard on the radio (`im radio`: „heute · nts 1"), under the
library's figures, or under `zuletzt gehört` for somebody the library does
not have. kessler keeps it, one line per artist and at most two thousand,
in `radio-heard.toml` beside the settings — written only when a station
names somebody, and read only when an artist's column asks.

each view — the music, the radio, the podcasts, the ipod — keeps its own
side (back from the podcasts it stands at once as back from the radio, and
does not slide in again): whatever was open beside it when the switch went
elsewhere — `informationen`, the log, the lyrics, `andere künstler:innen`,
the equalizer — is open again when the switch comes back, whichever way it
went round. the first time, the radio has `informationen` open (or shut, as
it was last left, `[ui] radio_info`) and the podcasts and the ipod have
nothing beside them.

`informationen` opens with the radio and is only about whom the station
plays; what the show on now is stands in the program. while the station
names nobody, it says that the station gives no artists right now, then what
its stream says and whom it was heard playing before. a right click on a station offers `abspielen`, `ähnliche stationen`
and `hinzufügen` or `entfernen`. `ähnliche stationen` lists eight stations
like it in place of those kept, headed `ähnlich wie …`, which offers
`schliessen`; escape goes back too. nobody publishes which stations the same
people listen to — radio browser counts votes and plays per station, last.fm
knows no stations — so „like" is what the directory's users said of them:
asked for by its first three genres, and ranked by how many of its genres
they share, then by its language and land, then by how liked they are;
without genres, by its language and land alone. the side slides in and out
as the library's does.

what is known about a station stands in the second column (always): the
station last clicked or stood on with the keyboard, else the one on the air,
else the one under the keyboard. under its picture and facts it has two
groups of words under small heads, as an episode's page: `hören` —
`abspielen`, or for the station on the air what the play key does, `start`
or `pause` — and `liste` — `merken`, or `entfernen` for one kept, which asks
`wirklich?` first. the column beside it gives that station's program where
kessler can read one, also before it plays; `gerade gehört` belongs to the
station on the air, and another station's page says `der sender ist nicht
eingeschaltet` there. its links — the
wikipedia article and its own page — stand one under the other under `mehr
lesen`, as an artist's do. the column is headed `sender`, and the station's
picture is small with its name beside it in the larger, bold face, as a
record's title stands by its cover, and land, genre and bitrate under the
name, at the label's size in the color `flac` has beside a title, as a
record's facts are, their first line as far under the name as a record's
line under its name in the music. the podcasts set their pages the same way: the name in
the bold face, who makes it in the second tone, the facts in the color of
`flac`. playing another station puts away what was asked about the one before.
in the narrow window, which has no room for the column, `über den sender`
shows it at the foot of the stations, with `abspielen`; where the window
slides its columns along, a click on a station slides on to its page. under nts's show on now,
`informationen` also gives the program's sentence about it; it runs as an
artist's column does — the show's name, its picture under it, the sentence,
then where else it is to be found (its soundcloud, its youtube, from the
links in the program's description) under `mehr lesen`. lines that only
name such a place are left out of the sentence, and with no address to them
they are not shown at all. on the radio the search field says `stationen
suchen`, under the podcasts `podcasts suchen`, and the library `musik
suchen` (`search library` in english); shut on the compact line it is as
wide as the widest of the words it may say, with the same air on both sides,
in every view. in the narrow window the radio keeps its own strip: the
stations with what was heard, and the side sliding in beside them while it
is open.

where a station logs its songs in spinitron (kzsu, so far), what it logged
stands in for the title its stream does not send: the newest of its
now-playing page, asked every 30 seconds while it plays
(`KESSLER_SPINITRON_ENDPOINT` points elsewhere for testing). the log says
whether spinitron answered. kzsu is known by its stream, its page or its
name; when the widget names nothing, spinitron's own page of the station
(`spinitron.com/KZSU/`, `KESSLER_SPINITRON_PAGE`) is asked instead.

a click on the station in the header goes to the radio from the library,
with the station under the keyboard; a click on a track from the library
playing goes back from the radio to the library, to the track.

the keyboard's row among the stations wears the dark marker as a row in the
library does; a click anywhere outside the stations' column lets go of it
(the station playing keeps its arrow), and the arrow keys or a click on a
station take it up again.

links, here and under `mehr lesen` in `informationen`, stand after a `›` and
are cut short with `…` when long; a page's address loses what follows `?`.

`i` on the radio shows `informationen` about whom the station names; while
it names nobody, the station itself at length — its picture, the show on
now, the facts, the whole article and its links.

where a station publishes its program, `programm` stands over `gerade
gehört`. both are set as on the phone: the time at the left in the mono
figures, in a column of its own, and the title beside it. the shows that went
by while it was listened to are faint, the next ones stand with the time they
begin, and the one on now is bold, with the arrow and the accent only while
the station is heard (paused it is in the ink); under its title its picture,
as large as the pictures on the pages (in its own shape where `bildformat`
says so), the time it has left (`noch 42 min`), what it is, whole, in the
size of the words, and under `mehr lesen` where else it is to be found. what was
heard has `jetzt` in the accent for the song on now, the time for the
others, and under the title who sings it, with `gemerkt` in the accent for a
song kept. so far that is nts, both
channels, from the program its own site uses (`nts.live/api/v2/live`; the
program is kept while the station plays, so the head names the same show in
the library; the log says which was found;
`KESSLER_MONTEZ_ENDPOINT` and `KESSLER_MONTEZ_SCHEDULE` for stand-ins), asked
when the station is tuned in, as the shows change, and every quarter of an
hour; a stream can only say what plays now, never what comes after. while nts
sends no title in its stream, the masthead shows the show on now.

`über den sender`, under the stations, is the station on the air, or the one
under the keyboard: its picture with its name beside it, and on one line under
the name what is known of it — country, language, genre, bitrate — then a few
sentences, then its links, `wikipedia` and its page, on one line. its picture
is the directory's, or, when there is none or it is not one that can be shown,
its wikipedia article's. what is known comes from the directory and from what
the station says about itself as its stream begins (the
shoutcast/icecast `icy-description`, `icy-genre`, `icy-url` and `icy-br`,
shown as `bitrate`; servers' placeholders such as „unspecified description"
are left out), and the station's wikipedia article, `aus wikipedia`, in the
window's language or, without one, in english or whichever there is. the
article is found by the station's page rather than its name — wikidata keeps
every station's official website — so „nts.live" finds nts radio and not
something else called nts. it is asked once and kept in `radio-about/` beside
the config; nothing found is asked again after thirty days. without an article
the station's own sentence stands there instead, `vom sender selbst`. either
is cut to its first sentences.

a station whose address is a `.pls` or `.m3u` playlist is played
from the first stream it names (playlists naming playlists are followed three
deep). a stream that breaks off is tuned in again, up to four times in a row,
after 2, 4, 8 and 16 seconds (`verbinde…` meanwhile, its dots going); one that holds for
thirty seconds earns its tries back. under the pointer a line under `gerade
gehört` offers `merken` at its end: the song goes to `gemerkte lieder`, and
`entfernen` takes it out again. the songs kept open with `u` or with their
row over the stations, in the place of `informationen` or whatever else
stands beside the program, so the columns keep their width; the
same or their head closes them, and `i`, `y`, `t` or `z` takes their
place, as each of those does with the others. (with a column for everything open, they have one of
their own.) the column lists them newest first, who and what, and under it the
station and when it was kept (`nts 1 · 16. dez 21:30`); a click shows who
sings it under `informationen`, `entfernen` lets go of it. the keyboard goes
on into it from what was heard while it is open. the narrow window's one
column keeps them under what was heard. with a
last.fm account connected, the tab `radio` has two more rows under `last.fm`:
`scrobbeln` (`[ui] radio_scrobble`, on by default) sends what a station names
as „artist - title" like any track — playing now when it starts, and listened
to after four minutes, or when the next comes if it was heard from its start
for thirty seconds (its length is unknown, so last.fm's „half of it" cannot be
asked) — and `gemerkte lieder lieben` (`[ui] radio_love`, off by
default) loves a song when it is kept. the lyrics column shows the words of
what the station plays (not timed: where the song began is only roughly
known). a station found in the directory brings its picture, which is fetched
once into `radio-logos/` beside the config and shown in the station's column
and to the system (now playing, the menu bar).

outside the window, what a station plays is said like a track: the menu bar
and its menu, the system's now-playing panel and mpris (with the station's
picture), the screen saver and, under linux,
the notification. a station that cannot be reached says so in the status line
(`radio: … ist gerade nicht zu erreichen`); what exactly went wrong goes to
the log, under `radio`.

the stations kept are in `radio.toml` beside the config, one `[[station]]`
with `name`, `url` and perhaps `favicon` each, and the kept songs as
`[[song]]`; it can be edited by hand. streams and the
directory are reached through `curl`, as everything else in kessler is.
nothing of the radio is read, held or fetched before it is opened, and what
it held is let go of when it closes.

### the equalizer

`z` opens the equalizer in the side, in the music, the radio and the
podcasts alike — it sits where everything goes on its way to the card, so
one setting holds for all three, and the scope draws what is heard. `z`
again, or `schliessen` in its head, puts it away; the sound stays as set.

ten bands an octave apart, 31 hz to 16 khz, each a peaking filter an
octave wide, up to 12 db up or down. they stand up as the timeline lies
down: a thin rule each, thickening under the pointer, the part from nought
to the setting filled in the accent, the knob only under the hand, the value
on a badge (`+3,5 db`) while it is over or held. drag a band, click where it
should be, turn the wheel over it (half a decibel a notch), or double-click
it flat. behind them the curve all ten make together, drawn from the same
filters that play — what is heard, not only what is set; with the bands an
octave wide their neighbors overlap, so the curve can stand a little above
or between the knobs.

over the bands: `an` and `aus` — off, every sample goes through untouched —
and ready-made settings, `flach`, `mehr bass`, `weniger bass`, `mehr höhen`,
`stimme` (for speech: less rumble, more presence) and `loudness`, then
`eigene 1` and `eigene 2`, one's own (`[ui] eq_own_1`, `eq_own_2`). the one
that holds is underlined, in the ink, as the menu's tabs along the top are,
and has no plate: where the keyboard stands on it, the line is heavier.
an own one is opened with a click and from then on keeps the bands as they
move — nothing to save (`[ui] eq_slot`). a ready-made setting chosen lets go
of it. off, `an` and `aus` are all the column shows: the settings and the
bands are kept as they are, and back with `an`.

`z` or a right click on the volume rule, or on the word `vol` beside it,
opens and closes the column (the right click on the word). by keyboard, `→`
goes into it: `↓` `↑` and `←` `→` from word to word and band to band, `shift` +
`↑` `↓` half a decibel up or down, `enter` flat again. the curve stays
inside the field: bands raised side by side add up past the top of the
scale; up to ten decibels it is drawn true, past that it leans into the
field's edge and never reaches it, rather than being cut off or running over
the words above. near the top, a band's badge stands under its knob.

the names under the bands (`31` … `16k`) lie on their side, turned a quarter
clockwise and read from the top down, where the column is too narrow for
them standing.

**no clipping.** whatever the curve raises, the whole is first lowered by the
curve's highest point, so a raised band cannot push the sound past full scale
and break up; under the bands it says by how much (`um 6 db leiser, damit
nichts übersteuert`). raising the bass makes the rest quieter rather than the
bass louder — that is the honest version of the same curve.

**no clicks.** a change walks to the new setting over 60 ms, the filters
worked out again every 32 frames on the way, and a seek forgets what they were
ringing with. with every band at nought and the walk over, nothing is done.

kept in `[ui]`: `eq_on`, and `eq_gains`, ten numbers in decibels from 31 hz
up (`"5.0 4.0 2.0 0.0 -1.0 -1.0 0.0 1.5 3.0 3.5"`).

### the lyrics

`y` puts the words of the song into the side, where the artist's column goes,
and takes them away again. they are the words of what is playing, so they can
be read along; with nothing playing, of the track under the cursor. the head
says `liedtext` (under the pointer `schliessen`, which closes the column), the
title stands under it, wrapped where it is long, the artist under that, and
over the words where they come from.

they are looked for in two places. first in the file itself: an id3 `USLT`
frame, or a `TXXX` frame named `LYRICS`, `UNSYNCEDLYRICS` or `USLT` (which is
what ffmpeg writes), in other formats a field of any of those names. then at
[lrclib](https://lrclib.net), an open collection that needs no key: kessler
searches it by artist and title and takes the first answer whose length is
within four seconds of the file's, timed words before plain ones. what lrclib
said — the words, that the song is an instrumental (`ohne worte`), or that it
had nothing (`kein liedtext gefunden`) — is kept in `lyrics/` beside the
library database, one file a song, so it is asked once. `neu suchen` at the
foot forgets it and asks again. if lrclib cannot be reached the column says
so and asks again the next time the song is shown.

timed words follow the music: the line being sung is in the accent and the
column keeps it in the middle, and a hand that scrolls away to read ahead is
left alone until the next line begins.

### the artist

`a` (or a right click on a name → „über künstler:in") gives the fourth column to
whoever is being looked at: the name picked in the first column, else the
artist of the track under the cursor — the track's own artist, so a
compilation shows who sings — else of what is playing. it follows as you move.
the head says `informationen` (under the pointer `schliessen`), and the name
stands under it, wrapped where it is long.

a row of the queue says its title and, at its end, always its artist — as
wide as the name, up to four tenths of the row; a long title fades out
before it rather than the name going.

a right click on a name, a track, a record, a row of the queue or of an open
list → **`über künstler:in`** opens it on that artist, whoever the cursor is
on. it stays there until you pick a name, move the cursor or the music moves
on, and then follows again.

what it shows: a picture, screened like the covers; under it, as an
episode's page says its podcast and date, a sentence in the larger type and
the ink of the paragraph about them — what a person does, where they are from
and their years, as one would say them (`pianistin, sängerin, geboren 1990 in
danzig.`, `geboren 1946 in memphis, gestorben 1994.`, `gruppe aus manchester,
1976–1993.`, `seit 1986` for one still going; a person's years are their
life, a group's its time, as musicbrainz counts them). what they do is
wikidata's word: only occupations of music, two at most, what they play or
sing before composing, producing or conducting, and `musiker:in` only where
nothing says more; for someone born before 1900, composer first. german says
it as wikidata has them addressed, `pianist:in` where it does not say. where
it knows no occupation a person is not called one; a group, an orchestra or a
choir is. musicbrainz's short note that tells two of one name apart stands as
a sentence after it (`us soul singer.`) — only where no paragraph and no
occupation is shown: it is english, and says mostly the same — and under it, small in the facts'
color, their style: musicbrainz's genres, or where it has none the first
tags that name a kind of music (not `seen live`, `american`, `female
vocalists` and the like); a paragraph about them; the members or the groups; then
what of them is in your library and your own note; who they are like — the
ones in your library a click away; and links to read further — their own
website first, where there is one — (wikipedia, discogs,
bandcamp, their site, last.fm, musicbrainz, and your own). the prose in the
information columns — the paragraph about an artist, your note, what
wikipedia or the station says about a station, a show's description — stands
with a little more air between its lines than a row has (1.32 times its
size; and there only), and so do a station's facts and the small notes in
those columns, such as `nichts gefunden — …`.

the first time an artist is shown, the sources are asked, once, in the
background and side by side, and the column fills as they answer — a picture
and the paragraph mostly within a few seconds, however long the slowest
takes: **musicbrainz** for who it is and the links — the artist
last.fm's page names, where a key is set up, the page is under this very name
(not one last.fm corrected it to) and it names one; else the best
of musicbrainz's own search whose name or alias matches, and none where two
of that name score all but alike (five points apart or less: „hiromi" there
is first a singer who died in 2010, the pianist not among the first),
since another's facts are worse than none; among those, the one wikidata
knows as the only musician of exactly this name, and where musicbrainz finds
nobody of the name, that one — **wikidata**, by musicbrainz's
number, for what they do, the articles about them and a picture;
**wikipedia** through wikidata's link
— never by name, because „coil" by name is a spring — in the window's
language first, **deezer** for a square picture when the name is exactly
theirs, and **last.fm**, when a key is set up, for tags, similar artists and
a biography where wikipedia has none. until musicbrainz has said who is
meant, the column shows the only musician wikidata has of exactly this name,
where there is only one; if it turns out to be another, that takes its place.
where wikidata or wikipedia does not answer, the words already there stay, and
the artist is asked again the next time rather than kept without them.
from wikimedia only pictures at commons are taken, which are free, not those
a wikipedia keeps for itself. what they said is kept in
`artists/<key>.toml`, `.jpg` (the square picture) and `-full.jpg` (wikipedia's
uncut, else the same) beside the library database, and read from there from
then on — the column works without a network. an artist looked up before
occupations were asked for is asked for that once, by itself, when shown; so
is one musicbrainz said nothing about, which may only have been too busy.
`aktualisieren` asks again,
replacing what was found and nothing else — after it, small as `flac` after
a title and in brackets, when it last did (`(aktualisiert vor 3 tagen)`); an artist looked up before there
was an uncut picture shows the square until then.

at the foot of the column, under `quellen`, as a book lists its sources at
its end: where the picture shown is from — `wikimedia commons` or
`wikipedia` with who made it and under which license, as wikimedia says, or
`deezer`; `bild: eigenes` for one chosen by hand — where the text is from,
`eckdaten: musicbrainz`, and `beruf: wikidata`, each a link to the page it is from — a
picture with no page of its own to the wikipedia page it was taken from. all
are set alike, `›` and the words; one with nowhere to go (`bild: eigenes`)
too, without a plate or a click.
while they are being asked, the column says so under the picture —
`lade informationen`, its dots counting up from one to three and round
again.

the paragraph is kept in **every language the window speaks** — german,
english and japanese — where wikipedia has it, so
switching the window's language switches the paragraph too, without asking
again. where the window's language is missing, another is shown with its
language beside the source — `aus wikipedia (de)`. an artist looked up before
a language was asked for is asked again by itself, once, when the column shows it in a
language it has no paragraph in (`artists/<key>.toml` remembers the languages
asked as `asked`). while it is asked, the paragraph in the other language
stays away and only `lade informationen…` stands there; when none is found, it
comes back. the source stands over its paragraph, the way every other heading
in the column does — `aus wikipedia` over the text.

a source that says it is busy — musicbrainz does when it is asked too quickly
or has too much to do — is asked again after two seconds and after five more,
musicbrainz five times over twenty seconds;
only then does the column say so, in words: `musicbrainz.org ist gerade
überlastet — später noch einmal`, or that a source does not answer, or that
there is no network; any other refusal only names who would not answer
(`… gibt gerade keine auskunft`). the line stays for six seconds and then
goes. the same for covers, years and genres. all questions to musicbrainz,
from the artists, years, genres and covers together, wait their turn at one a
second, and every request names kessler, its version and its public page, as
musicbrainz and wikimedia ask. where musicbrainz
stayed silent, what the others said is shown, and the next time kessler runs
and shows the artist, it asks again; what was known before stays.

every search says in the **log** what it brought — `boards of canada: text
(de, en) · bild · 2 mitglieder · 8 ähnliche` — or that nothing was found.

**menu → musik → über künstler:innen → ergänzen → `fehlende suchen…`** does this for every
artist in the library the sources have not been asked about, or not about
everything, in the
background, at musicbrainz's pace (a second or two an artist, some seconds
for a group with members), so the column already has them when it is
opened. **aktualisieren → `alle neu suchen…`** asks again about everyone — the oldest
answers first, so a run stopped halfway has renewed what most needed it;
what you wrote yourself stays. the row and the status line count while a
run goes; a click stops it, and what was found stays; the log says when it
started and how it ended. not at the same time as the search for years or
genres, which asks musicbrainz too.

a name in the column that is **not** in your library — a similar artist, a
member, a group — opens its own page in the same column on a click, looked
up the way anyone else is, with `← <the one before>` at the top to go back.
under the pointer `kopieren` stands at the right of the row: a click there
copies the name instead, for a search elsewhere.

`bearbeiten…` opens a form of five fields — from, active, style, link, note —
for what the sources do not know or get wrong. what is written there wins
over what was found wherever both exist, and a new search never touches it.
`bild aus datei…`, in the form, chooses the picture by hand; a search then leaves it alone.
tab moves between fields, enter saves, shift-enter makes a new line in the
note, escape leaves.

after what there is to know about them — under the paragraph and the
members — **in deiner bibliothek**: the library's own figures for
them — records, tracks and how long they play, how often they were played,
since when they are here and when last heard. before it, as on discogs, **who
is in it** for a group — the members, current first, with their years
(`2005–heute` for one still in it) and
the other groups each of them is also in — and **which groups** a person
plays in. musicbrainz says so; the first six members are asked about one by
one, at its pace, so a group takes some seconds longer the first time.
names that are in your library are a click away, in the second tone; the
others stand in the ink, a former member as a current one, with `(ehemalig)`
after the years in the small line under the name — which is set in the
name's color, not the heads'. where nothing linked bandcamp
or discogs, the column offers a search there instead.

**menu → musik → über künstler:innen → exportieren → `als markdown…`** writes everything gathered, one page an
artist, into a folder `kessler künstler:innen` wherever you choose — for a
notes program, or to keep. the facts go in yaml front matter (name, kind,
origin, active, style, tags, musicbrainz id), the rest as the column shows
it, with the picture beside the page. reading such pages back in is not
built yet.

### other artists

**`o`** (for others) gives the fourth column to the **other artists**: who the
artists in your library keep naming as similar and who is not in it yet, the
most named first. on the right, how many of your artists name them; under
each, which ones, the likest first. it is not a recommendation from outside:
it is counted from your own library, from what the artist column has kept
about each artist. someone named by only one of them is that artist's taste,
not the library's, and is left out. being about your own library, the column
is there with the music and the ipod, not on the radio or the podcasts.

a click on a name opens their page in the artist column, looked up like anyone
else, with `← andere künstler:innen` at the top to go back. `o` again, or
`schliessen`, closes the column.

at the top of the column, `verzweigt zeigen` (`[ui] others_tree`; `als liste
zeigen` goes back) sets each of them as a tree in braces: their name, a
brace round up to four of your artists who name them — in the ink where they
find them very like (a measure of a half or more), in the faint tone where
less, in between without a measure — and beside each of those a brace round
up to three others they name who are missing too, the most named first. so
one name leads to the next: every name in the tree opens their page, and
under the pointer stands on the plate a row has there. the braces are drawn
in the manner of muto's ⎧ ⎨ ⎩ (square ends, round shoulders, a point in the
middle), which has the pieces but none to fill between them; round one name
alone, a short stroke. each level stands as wide as its widest name among
the trees shown, at most a third of the column, so the braces sit close by
the names, left, and in the same place in every tree. each brace is in the
tone of the names it holds — the first in the likest one's, the second in
the others'.

the count uses last.fm's **similar artists with their measure** (up to 30
each, `artist.getSimilar`), which every search keeps beside the five names the
page shows. artists searched by an older version have only those five names
and no measure; they count all the same, and the foot of the column says how
many there are — `alle neu suchen…` brings them up to date. the foot also says
how many of your artists the count was made from; `fehlende suchen…` there
asks about the rest. nothing is asked of the network for the count itself,
and it is made again whenever something new is found about anyone.

### podcasts

a view of their own as the radio is: with `podcasts` on under allgemein
(`[ui] podcasts`), the masthead's switch has `podcasts` beside `musik` and
`radio`. an episode whose server does not connect within fifteen seconds, or
sends nothing for a minute, is given up on and says so. nothing is read or
fetched before the view opens, and all of it lives in `src/podcast/` and its
columns, so it can go again as easily as it came. choosing `musik` or
`radio` puts it away; an episode playing plays on.

- **the podcasts** — the first column, headed `abos`: `alle`, then `offen` with how many:
  every episode begun and not heard to the end, under its own head
  `angefangen` at the top, then every one not begun that came out since its
  podcast was followed, under `heute`, `diese woche`, `älter`; never one
  archived — what is heard to the end leaves by itself. heard to the end,
  or marked heard, an episode is archived with it, out of every list;
  marked unheard it comes back (one archived while unheard stays archived),
  and its file stays until it is archived by hand. then `heruntergeladen` with
  what the episodes fetched take on the disk beside it — while archived
  episodes are hidden, what of it is theirs too: `56.4 mb archiviert` where
  it is all theirs, `84 mb · 56 archiviert` where part, and the empty list
  then says `1 geladene folge ist archiviert und ausgeblendet` with
  `archivierte einblenden` under it — then the podcasts followed. while the
  search field holds something it searches the podcasts rather than the
  library, and the column lists what it found in two blocks, each under a
  head of its own with its count: `in deinen podcasts` — `folgen` with how
  many episodes match, which, chosen, lists them all in the episodes column
  as `alle` does, then the podcasts followed the search found something in
  (in the name, the author or an episode), in the column's order, each with
  how many of its episodes match; the others are left out — and, well apart below
  it, `neue podcasts`, what apple's podcast directory found (the itunes
  search api: free, no key), asked once the field stands still, without the
  podcasts followed. the episodes column narrows to the episodes whose
  title, description or podcast's name hold every word between them, its
  head counting them (see below). a feed's address goes to the directory
  alone.
  case and accents do not count: `muller` finds „Müller". as
  the radio's stations do, a row offers a word at its end under the pointer:
  `folgen` for one found, `entfernen` for one followed (`gefolgt` stands
  there while the pointer is elsewhere); a click on the word follows or lets
  go, anywhere else on the row chooses the podcast. a right click on it, or
  `v` on the one chosen, opens its menu with the same: `folgen`, or `nicht
  mehr folgen`.
- **the episodes** — the second (video episodes are left out of an episode
  with a video and a sound file the sound is taken, one with only a video is
  not listed): those of the podcast chosen, the newest first, or under
  `alle` those of all followed, the newest first, each with whose it is.
  eighty at first, and eighty more each time the list's end comes into view,
  as `zuletzt hinzugefügt` does in the library. under `heruntergeladen` the episodes fetched
  whose files are still there, the newest first, whether their podcast is
  still followed or not (kessler notes each one fetched in `podcasts.toml`).
  each is set as a record's head is in the track list: its podcast's picture
  small, the title in the bold face, under it whose it is as a record's
  artist — the plain cut, the second tone (where the list holds several
  podcasts) — then the day on a line of its own, small (`heute`, `gestern`,
  from the day before that on the date), and under it how long it plays or
  where you are — `noch 12:30`, `gehört` (heard ones in the quieter
  tone). where the list comes newest
  first, `heute`, `diese woche` (the last seven days) and `älter` stand over
  its parts. under the pointer a row offers `archivieren` in the top right
  corner of its plate, as far in from the top as from the side
  (`zurückholen` for one archived) — in the ink once the pointer is on
  the word itself, as every word at a row's end (`entfernen`, `merken`,
  `wirklich?`) is. one fetched says `heruntergeladen` in the
  accent (before how far it was heard, on the last line; the small lines
  in the color `flac` has; beside a picture a little taller than the lines,
  in the middle of its height, each of the two large lines a heading's step
  under the one before, as a record's in the music, the small ones at the
  small face's own step: the title, whose it is, the day, then
  `heruntergeladen` and how far it was heard — `noch 18:29`, `noch nicht
  gehört` or `fertig gehört`; the row's picture is always the podcast's, the episode's own
  stands in the third column). begun and not heard to its end (or playing),
  a thin line under its picture says how far it was heard — as thick as the
  timeline at rest, in the rule's tone, what was heard over it in the second
  tone; picture and line share the square, the picture cut from below, so
  every row keeps the same height (off with `hörstand: nur die zeile`, see
  below). the one playing has the arrow before its
  title, an archived one's picture is quieter. in the first column `alle`,
  `offen`, `heruntergeladen` and `gemerkt` are views, set as `alle` and
  `zuletzt hinzugefügt` over the artists: in the second tone, the one chosen with the
  arrow; a podcast chosen is bold on the darker plate, and the one whose
  episode plays has the arrow and the accent. a right click opens its menu:
  `abspielen`, `in die warteschlange`, `archivieren`, `ab hier archivieren`
  — this one and every older one under it, to clear a long `alle` down — and
  `datei löschen` — or, for one not fetched, `herunterladen` —; on one of several
  picked, the same for all of them (`markierte herunterladen` while any is not
  fetched).
  episodes are carried into the queue as tracks are: picked up from the list
  — the ones picked together, where it is one of them — and let go at a
  place in the queue, a hair in the ink saying where; a row of the queue is
  carried to another place in it the same way. carried while the queue is
  put away, it comes out for them, and stays out once they are put down in
  it (as the music's queue does); archived episodes go into it too, by the
  row's word, the menu or a drag. a right click on a row of the queue, or `v`,
  opens its menu: `abspielen`, `entfernen`, `warteschlange leeren`, and
  `herunterladen` (or `datei löschen`), `merken` and `als gehört markieren`
  as in the list; on one of several picked, for all of them. the one playing
  can be neither played nor taken out from there. `w` puts the queue column away and brings
  it back (`[ui] podcast_queue`); with `informationen` or the log in its
  place, `w` brings the queue back. empty, the queue says how something gets
  in, in one line, as the music's does. an episode taken over by music or
  the radio goes back to the head of the queue, where it stood. the heads of
  the columns do nothing under the pointer where they have nothing to do,
  only their words at the end do; the queue's says how many are still to
  come (`noch 2`), and `leeren` under the pointer. a count at a head's right
  end is in the head's own color, as its name is. each row of the queue is
  set as a track of the music's queue is: the episode's title at the left,
  its podcast at the right end in the same size, no length — played faint,
  playing in the accent, to come in the second tone. podcasts that cannot be reached say so at the
  foot, where last.fm speaks, for a few seconds once the round of feeds is
  read — one by its name, several as how many (`3 podcasts sind gerade nicht
  zu erreichen`); the log has each with what went wrong (the message stood
  over the list, with `ausblenden`, and the list jumped as it came and
  went). so do an episode that will not fetch and a search that fails. `t`
  shows the log in the queue's place, and closes the column again. `i` shows
  `informationen` in the queue's place, as on the radio and in the music —
  `i` again, or `schliessen` at its head, puts the column away, the queue
  under it with it (`w` brings that back) —:
  the page of the podcast playing — picture, makers, how often it comes, its
  site, what it is about — with the episode playing over it, or, while none
  plays, the chosen podcast's; it and the log take each other's place. the darker plate on `alle`, `heruntergeladen`, `gemerkt`
  or a podcast goes over to an episode as soon as one is clicked, as it does
  between the music's columns; the view keeps its arrow. `heruntergeladen` with
  nothing fetched says so. the episode's column offers `teilen`: its title
  and podcast and an address anyone can open go on the clipboard — the
  episode's own page where its feed names one (`link` in the item), else its
  sound file. `datei löschen` (in the column and in the right-click menu)
  works on the episode playing too: it stops, where it was is kept, and
  played again it is fetched anew and goes on from there; one still coming
  in has its fetch let go of. this, the search field's words, a key — stayed
  inside kessler, and nothing pasted came in from outside. episodes are
  picked together as tracks are: with the command key held one more, with
  shift all from the one looked at to the one clicked; with two or more
  picked the third column offers to do to them all at once — `in die
  warteschlange`, `archivieren` (or `zurückholen`, were they all
  archived), `dateien löschen`, `auswahl aufheben`.

the first column's head turns its order, as the artists' does (`[ui]
podcast_order`): `zuletzt` — whose newest episode came out last first, the
order it begins in —, then a–z (↓), then z–a (↑). a podcast with new
episodes says how many after its name: `2 neu`.

**new episodes**. while the podcasts are on, kessler reads every feed
followed again quietly — at the start, every half hour, and as the view
opens when the last look is more than five minutes back. how often is `neue
folgen` → `nachsehen` in the podcasts' tab (`[ui] podcast_check`): every 15 or
30 minutes, every hour, every three hours, or `nur von hand` — then only
`jetzt nachsehen` under it, or `aktualisieren` at the end of the first
column's head under the pointer, looks (both say `sehe nach` while it does,
their dots going round, one to three) — at rest that place says how many
podcasts are followed, or how many a search found, as the stations' head
does — (the feeds are still read once as the view first opens, to have
something to show). a feed in the home network (`localhost`, a private
number, a name without a dot, `.local` …) is not read with the others, only
while its podcast is chosen. the foot says `sehe nach neuen folgen` while feeds are read, except for the look at the start while kessler starts somewhere other than the podcasts: that one stays quiet until the podcasts are opened. an episode out since the podcasts were last left, and
not yet begun, heard or archived, is new: `neu` (`new`, `新`), small and set
close in the ground on a small plate of the accent in the top right corner of
its picture, the same air round its letters on every side; how many beside each podcast in the first column and as `{n} neu`
beside `alle` (only the podcasts' own view says it). leaving the podcasts
counts as having looked (`seen_at` in `podcasts.toml`); the very first time,
nothing is new. the head offers `folgen` / `nicht mehr folgen` for the
podcast chosen. a click picks an episode, a double click plays it; until it
plays, `lädt` stands where the row says how far it was heard, its dots
going.
- **the episode** — the third. with the navigation items over the podcasts
  (`über den künstler:innen`) it always stands, and says `ein klick wählt
  eine folge, ein doppelklick spielt sie` until one is chosen. with the
  navigation in a column of its own it is there only while an episode is
  chosen: until then the other two share the row, half each, and it slides in
  with the first one clicked or stepped to and out again once none is. `esc`
  in the episodes lets the episode go. a view or podcast chosen after it
  keeps the episode where its list holds it too, and lets it go where it does
  not; `alle abos` always lets it go. headed by what it is: its place and its
  podcast, `folge 233 von the vergecast` (`staffel 2, folge 5 von …` where
  the feed counts seasons, `folge von …` where it counts nothing) — where
  the column is too narrow for that, the podcast
  alone; the head clicked, the podcast is chosen in the first column, its
  page and its episodes beside. then its title, in the plain cut as an
  artist's name in `informationen`, on the
  line every other column's first row stands on, as an artist's name heads
  their page, and like it outside what scrolls, so it stays while a long
  page is read; under it the podcast's picture (fetched once its feed
  is read, screened as a station's is) — or, the episode's own where the
  feed gives it one (`itunes:image` in the item), fetched as it is looked at
  or played and then standing in its row in the list too — on the page a
  wider one where the feed gives it beside its square (`media:thumbnail`, an
  image's `media:content`, with its size or without — one without is taken
  once it is seen to be wider than tall), as the square is often cut from
  it; a picture that is
  not square stands in its own proportions, as tall as the square would be
  (176 points at most, so every episode's page has its picture at one height),
  narrower where the column has no room for that, never cut or squeezed —, then
  under it, side by side in the small face, the day it came out (`heute`,
  `gestern`, else `16. dez`, the year after the month only when it is
  another, `3. dez 2025`), how long it plays in minutes (`50 min`,
  `1 std 12 min`) — once begun how much is left, `noch 32 min`, where its
  length is not known where it was left off, `bei 3:38`, heard to the end
  `fertig gehört` — and behind them, in the accent (grayed where it is
  archived), `gemerkt`, `geladen` (while it is downloaded `lädt` and how
  far) and `eingereiht` where it is in the queue;
  then what can be done to it, in three groups under small heads, each its
  words one under another, the groups side by side where the column has room
  for them (all three equally wide, so none moves when a word in another
  changes), else in two columns — the first two one under the other, the last
  beside them — and only where two do not fit either one under another: `hören` — `abspielen` (begun, `weiter` with where it goes on small beside it, `bei 12:30`) and `in die
  warteschlange` / `aus der warteschlange`, while it plays `pause` (or `play`
  while it is held, as the header's key says it) and the sleep timer,
  while it is fetched to play how far —; `datei` — `datei löschen` for one
  fetched, to have the room back (playing, it stops first), for one not
  fetched `herunterladen`, to have it without playing it (see below), each
  with how large the file is small beside it (`48 mb`; on the disk, or as
  the feed says), and
  while it downloads `abbrechen` with how far small after it, `9 %` —; `liste` —
  `merken`, `archivieren` (an episode archived is grayed in the lists, or
  left out of them — see below), `als gehört markieren`, `teilen`. its
  **chapters**, where it has any — numbered as a record's tracks are, the
  same numbers the timeline shows, each with where it begins at the right in
  the mono figures, lit while the hand is on that chapter
  there; listed in the feed (podlove's `psc:chapter`), in a file the feed
  points at (podcasting 2.0's `podcast:chapters`, json), or, in the fetched
  mp3's own id3 tag (`CHAP` frames) — the one playing marked, a click going
  there (and starting the episode there if it is not the one playing) — and,
  on the timeline too, while it plays: a mark where each begins — heard and
  not heard as with music, no other tint. with the pointer on the timeline,
  the chapter under it lights up and its number and name show by the pointer
  (a long name cut short; while the timeline is held, the time in its place)
  — in the compact header on the plate the volume's figure
  wears, in the super compact one small in the scheme's sharpest tone, and
  its row in the list wears the hover plate; the other way round, pointing
  at a row in the list lights its stretch of the timeline, with its number
  over where it begins. that is
  `striche`; `kreise` and `pfeil` (menü → darstellung → leiste oben → einstellungen →
  `zeitleiste`, `[ui] timeline`) draw the chapters as kessler on the iphone
  (unreleased) does. `kreise`: a dot on the timeline for each, the one playing
  a disc with its number in a color of its own, as is what is heard of it;
  under the pointer all of them grow to discs with their numbers, the one
  pointed at in the tone of its stretch beside it, and a click
  on one goes to where its chapter begins. `pfeil`: the numbers beside the
  timeline, and an arrow that comes out of it at the one playing and pushes
  its number away; a click on a number goes there. they stand over the
  timeline, and under it in the super compact header and in a narrow window.
  where chapters are too close for that, some of the marks are left out,
  never the one playing. without chapters all three are the same line, so with
  the podcasts off the row is not there; and what it is
  about, at content size as a station's text and an artist's are (a
  podcast's own description too); an episode reached through `heruntergeladen`
  or `gemerkt` shows its page as its feed has it, notes and wide picture and
  all, where the feed is read — and, the pictures its notes show, under them, each as wide as the
  column and as tall as it is (screened as the covers are; the one-point
  counting pixels left out). the links in what it is about — its own `<a>`s
  by their words, and any address written out — stand under it, a click
  opening each in the browser; a podcast's description has its links the
  same way. with none picked it says how one is.

  the podcast chosen has a head over its episodes, as a record's stands over
  its tracks: its picture, and beside it its name, who makes it (the feed's
  `podcast:person`s, else its author), then in the facts' color who is
  behind it where that is someone else — its author under the people, else
  its owner (`itunes:owner`), `new york times opinion`, `npr` — and how often
  it comes out — read off the
  days of its last episodes: daily, several times a week, weekly, every
  other week or monthly, on which day mostly, and about when the next is due
  — and its site as a link, and where the feed names one (`podcast:funding`)
  `unterstützen · steady.page`, a click opening it. a series (`itunes:type
  serial`) is listed from its first episode, by season and number where the
  feed counts them, and kept whole; an episode's place shows with its date,
  `staffel 2, folge 4` or `folge 4`; under them the start of what it is
  about, all of it after `mehr` (an action, so without the › links have;
  the rest slides open downward, and closed again with `weniger`, at the
  pace the side's columns slide in). `alle`, `offen`, `heruntergeladen` and `gemerkt`
  have none, their episodes being of many podcasts. the same page, at full
  size, is what `i` shows of the podcast playing. the pictures are read two
  at a time, each made small as it is read, and let go of once they have not
  been seen for half a minute. they are kept small on the disk too: where the
  server a picture is on makes one at another size, it is asked for at about
  600 dots rather than the 3000 × 3000 a feed names — apple's (most
  podcasts'), simplecast's, imgix's (megaphone and others, bounded so a wide
  one stays wide), acast's, npr's, squarespace's and substack's; a signed
  address is left as it is, and where the smaller one does not come, the one
  the feed names is fetched — and any other is made no bigger than 600 points
  as it is fetched, one at a time; one kept big before is made small the
  next time it is read; and fetched one after the other on one thread of
  their own, which hands the memory back after each (two at a time on a
  thread each which left each thread's unpacked picture behind — fifteen
  podcasts' came to half a gigabyte; all at once before). switched off, the
  podcasts' feeds go from memory too, every episode of every one, and are
  read afresh when they are switched on again. on linux kessler keeps to two
  allocation arenas, so what the threads reading feeds let go of comes back.
  only a podcast's newest thirty episodes are held, and any begun, so that
  `offen` keeps them; at the end of a podcast's list `ältere folgen laden
  (770)` reads its feed again and holds it whole while it is the one chosen.
  a feed comes whole over the network either way — rss knows no pages. feeds
  are read four at a time. what is held of each feed is kept on the disk too
  (`podcast-feeds/` beside the pictures), with what its server said of it —
  its `etag` and `last-modified` — so kessler starts with the podcasts there
  at once, and asks each server only whether anything changed since: one
  that has not answers `304` and sends nothing. feeds are asked for
  compressed. a feed that has moved for good — a permanent redirect (301,
  308) or its own `itunes:new-feed-url` — is followed at its new address
  from then on, said in the log. what the podcasts do out of sight stands at
  the foot, where last.fm says its: `podcasts sehe nach neuen folgen` while
  feeds are read (with how many, where several are), `podcasts lädt 45 %`
  while an episode is fetched; nothing while neither.
- **the queue** — the fourth, where the window has room for it: the
  podcasts' own, not the music's, laid out as the music's: what it has
  played, faint — an episode heard to its end, or only begun before another
  was put on, the last fifty, five of them in sight above the one playing
  and the rest further up — then the episode playing in the accent, then
  what comes after it in the second tone. a double click moves it as the
  music's queue moves its needle: on a played row, what came after it and
  the one playing come back as what is to come; on a row to come, the rows
  skipped become played. an episode stands in it once: the one playing
  cannot be put in again (`läuft gerade`), and a played one put in leaves
  the played rows. a played row goes with `entfernen`, and `leeren` empties
  both; once one is heard to its end, the next is fetched and
  played. `entfernen` at a row's end under the pointer, `leeren` at the
  head's; a click looks at one, a double click plays it now. one
  still to be fetched keeps its place meanwhile and says `lädt`, its dots
  going, the one playing staying on top until the new one starts; only
  then does it leave the queue, and one that cannot be fetched stays. kept in
  `podcasts.toml`.

a click on the episode playing in the header (or `shift` + `p`) goes to the
podcasts with it looked at, among the newest or, where it is too old for them,
in its podcast — as a click on a track goes to the library, or to the ipod it
plays from, and one on a station to the radio, from any view.

**kept, heard, asleep**. `merken` in the third column or the right-click
menu keeps an episode on purpose: it stands under `gemerkt` in the first
column (there while any are kept), says `gemerkt` in its row, and is never
archived or let go of by itself — not by `ab hier archivieren`, `archivierte
löschen` or `löschen nach`. `als gehört markieren` / `als
ungehört markieren` there too, for the ones picked together as well. while
an episode plays, its column has the sleep timer: `einschlafen`, then a
click each for 15, 30 or 60 minutes or the episode's end; the last eight
seconds fade out, then it pauses (at the episode's end, nothing from the
queue follows). while it runs, the foot says how long is left, `einschlafen
in 12 min`, wherever the window is — in the music too; under the pointer the
words give way to `+5 min`, five minutes more (set for the episode's end:
what is left of it and five), and `beenden`, off — fading out already, the
sound comes back. a feed's address typed into the search field (`https://…`,
`feed://…`) finds that podcast itself, to follow — a private feed, or one
the directory does not list.

while the search field narrows the episodes, whichever list the second
column shows — `alle`, `offen`, `heruntergeladen`, `gemerkt` or one podcast's — keeps
only the episodes whose title, description or podcast's name hold every word
typed between them — so a podcast found by its name and chosen lists its
episodes, and `nation klima` finds that podcast's episodes about the
climate. only
what kessler holds of each feed is searched: its newest thirty episodes (a
series whole), and those begun; a podcast chosen offers `ältere folgen
laden` at the end of its list as ever, and its older episodes are searched
too once they are read. nothing matching, the list says so.

the second column's head offers `archivierte ausblenden` / `archivierte
einblenden` at its end under the pointer (`[ui] podcast_show_archived`).
its name says what it holds and which list, as on the iphone (unreleased): `folgen
(neueste)`, `folgen (offen)`, `folgen (heruntergeladen)`, `folgen
(gemerkt)`, or the podcast's own name. the music's records' column likewise:
`alle alben`, `alben (zuletzt hinzugefügt)`, `alben (kompilationen)`, `alben (techno)`,
under an artist
plain `alben`.

while an episode plays, the header's arrows are how far they skip — `−10`
and `+10`, as far as the podcasts' tab says, or muto's rings with the seconds
in them under signs — and repeat and shuffle are not
there; the media keys skip the same way.

the columns share the row out evenly, as the library's and the radio's do,
and the gaps between them are handles: dragged, the column on the left takes
the width; a double click shares the row out evenly again (`[ui]
podcast_shares`; every start shares it out evenly, as the library's and the
radio's columns too — a drag holds until kessler is quit).
- **listening.** an episode is fetched whole into a folder of its own beside
  the library (`podcasts/` in kessler's data folder; the third column says
  how far), then played as a file beside the queue: the queue keeps its rows
  and its place, its repeat and shuffle leave the episode alone, and after
  it play goes on where the queue stood. taken up where it was left, so it
  can be skipped through like any track. one that starts from its start
  plays as soon as a megabyte of it has come in, and can be skipped through
  as far as has come — the timeline shows how far, ahead of the hand, in
  the receded accent under the fill, until all of it is there; one taken up
  further in waits until all of it is there. heard to its end (within half a minute of it), its file goes again.
  an episode is no song: it is not scrobbled, counted as a play, or looked
  up for words or an artist.
- **times and addresses in the notes.** in what an episode says about
  itself, the times it gives (`00:13:31 …`, `ab 1:02:15`) and the addresses
  it names (`npr.org/…`, `https://…`, a mail address) stand in the second
  tone, in the ink with a hand under the pointer: a time goes there in the
  episode playing, or starts the episode there; an address opens in the
  browser (a mail address in the mail program). a podcast's own description
  has its addresses to click the same way. only web and mail addresses open,
  wherever they come from (a feed, show notes, a station's entry); anything
  else — a file, a program, another kind of link — is not handed on.
- **downloaded without playing.** `herunterladen` — on the episode's page, in its
  right-click menu, and for several picked at once — fetches it in the
  background while nothing plays, one after the other beside an episode
  being fetched to play; its row says how far, `lädt herunter 34 %`, or `lädt gleich
  herunter` while it waits its turn, the foot `podcasts  lädt herunter 34 % ·
  noch 2 folgen`, and once there it stands under `heruntergeladen`. played while it comes
  in, its fetch is taken over rather than started again. an episode fetched
  this way is kept: heard, its file stays, and `löschen nach` does
  not take it either — its page says `heruntergeladen · bleibt`. only `datei
  löschen`, `alle heruntergeladenen löschen`, or archiving it with `archivierte
  löschen` on let it go. `herunterladen abbrechen` (on its page, or in
  the right-click menu in the place of `herunterladen`) calls a download off,
  waiting or under way. kept as `held` in `podcasts.toml`.
- **kept.** the podcasts followed and where each episode was left (every
  fifteen seconds while it plays, and when another starts), in
  `podcasts.toml` beside the settings. at the foot of the first column, how
  much the episodes fetched take on the disk.

the menu has a tab of its own for them while they are on, in parts, each
under a heading: `ansicht` (`register`, `archivierte folgen`), `springen`,
`neue folgen`, `dateien` and `gefolgte podcasts`:

- `springen` → `zurück` and `vor` (`[ui] podcast_back`, `podcast_ahead`): 10,
  15, 30 or 60 seconds each way, the lengths muto draws a ring for — 10 and
  10 to begin with. a 45 left in an older config is read as 30.
- `löschen nach` (`[ui] podcast_keep`), the archiving: `dem hören`,
  `7 tagen`, `1 mon.` or `1 jahr` (files fetched longer ago go as the podcasts open and every half
  hour, heard or not), or `nie`. never the one playing. 90 or 180 days in the config hold too,
  and stand among the answers while they are set.
- `archivierte folgen`: `ausgegraut` or `ausgeblendet` in the lists, as the
  second column's head switches it.
- `hörstand` (`[ui] podcast_heard_line`): `linie` — how far an episode was
  heard as a line under its picture in the lists, besides
  the words under its title — or `nur die zeile`, the words alone. `linie`
  to begin with.
- `archivierte löschen`: archiving an episode lets go of its file
  too; switched on, the files of those archived already go at once. never
  the one playing. under these rows the tab says in a few words what is what: archiving takes an episode out of the lists, `datei löschen` only frees the room, and `löschen nach` leaves alone what was fetched by hand.
- `alle heruntergeladenen löschen`, with what they take beside it.
- `ordner` · `im finder zeigen` (`im dateimanager zeigen` on linux): the
  folder the episodes are fetched into — `podcasts/` in kessler's data folder
  (`~/Library/Application Support/kessler` on a mac, `~/.local/share/kessler`
  on linux) — in the file manager. a file deleted there is played from the
  net again. an episode is fetched into a `.part` beside its file and
  renamed once whole, so a broken fetch never passes for an episode; a fetch
  broken off — the connection gone, kessler quit — goes on from where it
  stopped the next time it is asked for, where the server can send a part,
  else from the start. one broken off more than a week ago is thrown away
  at the start.
- `gefolgte podcasts` → `bilder` · `neu laden`: every podcast's picture let go of and fetched again
  (they are kept in `podcast-art/` in kessler's data folder).
- `gefolgte podcasts` → `speichern` · `als opml…` and `hinzufügen` · `aus
  datei…`: the podcasts followed as an opml file, the list every podcast app reads and writes —
  written to the desktop as `kessler-podcasts-<date>.opml`; read in, every
  podcast in it followed that is not yet.

in a narrow window (under 640 wide) the columns slide as the library's and
the radio's do, one at a time: `podcasts`, `folgen`, `folge` once an episode is chosen, and
`warteschlange` or `log` where it is open, the neighbors named at the foot
with an arrow — a click there, or `h` and `l`, slides on, the keys always
those of the column in sight. choosing a podcast
goes on to its episodes, choosing an episode to its page; `t` goes to the
log. the columns run down into the foot as the library's do, each for itself
one with words at the foot under it goes up out of their way, the others
stay down. the darker plate stands on what is chosen in the column clicked
last; in the others what is chosen keeps its arrow or its bold, as in the
music (a podcast or view lost it once an episode was chosen, and an episode
kept it wherever the click went).

not yet: fetching ahead.

### looking for a cover

`cover suchen…` (right-click a record) asks, side by side: **last.fm**, when
a key is set up — the picture its listeners settled on, first — then the
cover art archive through musicbrainz, deezer and the itunes search. last.fm's
gray placeholder star is left out; its picture is taken at the size it was
uploaded, or at the size shown where that will not come down.

a cover — like every tag the editor writes — goes into a copy of each file
first (`.kessler-<name>`, beside it). the copy is read back strictly, and only
when it still opens, still runs as long as before and, for a cover, still
names the same title, artist and album does it take the file's place.
otherwise the file is left as it was and the status line says why.

reading, each field is taken from whichever of a file's tags has it, the
primary one (id3v2 in an mp3) first — a title only in the id3v1 tag at the
end still counts. and a track that came out with neither artist nor album
is read again at every scan, even when its file has not changed, so a fix
reaches it without a full rescan.

### a measurement

**menu → über → `messen`** writes down how the window is doing, for when it
seems to work harder than it should. the row is only there while `alt` (`⌥`)
is held down in the menu, or while a measurement runs. while it runs, every
five seconds one line goes to `kessler-messung.log` beside the library: how
long the five seconds were, how many frames were drawn and how many a second
— in brackets, how many of those came with no pointer moving and no key
pressed — how long kessler's own part of a frame took (the middle one, the
one 95 % stay under, the longest), how long the longest logic part of a
frame took (playback, the database, what is told to the system) apart from
the drawing and in brackets which step of it that was, how much of one
processor core the program used, the memory it holds now and in brackets
the most it has held, what the
textures hold (`texturen 34 mb in 210 (schrift 16384×64, grösste cover-… 0.3
mb)` — every cover and picture and the glyphs' atlas, in megabytes, how
many, the atlas's size and the biggest of the rest), and what was going on —
`musik`, `vorne` / `hinten` / `unsichtbar` for the window, `skop` (the scope
in the search field), `menü`, `tastatur`, `cover-laden`, `podcasts` (their view open),
`feeds-lesen`, `folge-laden`. last, in square
brackets, the three places in the code that asked for most of the frames
nobody's hand asked for, as `file.rs:line ×count` — only those that wanted
the next frame within 50 ms, not those asking for one in a quarter of a
second or in two. click the row again to
stop; the file is then shown in the finder. started with
`KESSLER_MESSUNG=<file>` in the environment, the window measures from its
first frame into that file. a frame that takes longer than 40 ms gets a line
of its own at once, `langsames bild: 92 ms — titel 80, kopf 6, tasten 2, rest
4 · gedrückt: cmd+1`: its three longest steps, logic and drawing (`kopf`,
`erste spalte`, `alben`, `titel`, `vierte spalte`, `seite`, `fuss`, `menü`
and so on), the rest together, and what was pressed in that frame.
on a mac with a touch bar the measurement also says what the bar shows,
whenever that changes — `touch bar: kessler saga · 1712×60 px · ganze leiste
· die leiste gibt 856 pt`, or why it shows nothing — and while it shows a
picture, every five seconds how many were sent and how many of the last
one's dots were lit.

the podcasts say what they do too, each in a line of its own with the time
and the memory held at that moment (`· 330 mb` at its end, as every line
between the five-second ones has it): `ansicht: …` whenever the window shows
another view or list (`musik`, `radio`, `podcasts · alle`, `podcasts ·
geladen`, `podcasts · podcast <name>`, with how many pages further it was
scrolled and how many feeds are held), `neue folgen suchen: 40 feeds` and
`… fertig in 12.3 s · 5 neu`, each feed as it is read (`feed gelesen:
host/…/end · 7.2 mb · gelesen in 340 ms`, then `· 412 folgen · 2.1 s
(gewartet 0.4 s)` — or `unverändert`, or `fehler`), a feed taken from the
disk (`feed von der platte: …`), a search (`podcast-suche: 25 gefunden ·
0.8 s`), and an episode asked for (`folge laden: podcast — title · 96 mb`)
and come in (`folge geladen: 96 mb in 14.2 s`). what was said before the
measurement began keeps the time and memory of when it was said, and a
feed's address is written without what follows `?` or `#`, where a private
feed carries its key.

between those lines, what the sound of a podcast's episode is, each with the
time: which episode (podcast, title, address, whether it plays as it is
fetched or whole), the file's channels, rate and length as it opens (`ton:
…`), every change of them part way through and how far in (`wechsel nach …
s`), every jump, its end, and the output device's rate and channels as it
opens (`ausgabe: …`). an episode that changes its sound part way — an
advertisement put in, made another way — is kept at what it began with,
rather than played too fast or too slow. the device's name stands in
`ausgabe: …` too; while something plays the device is asked every three
seconds whether it still runs at the rate it was opened at, and a change is
written (`ausgabe gewechselt: … jetzt … hz (geöffnet mit … hz)`) — a headset
switching to its microphone's mode, or another program setting the device,
would play the sound at the wrong pace. and what was said before „messen"
began is kept for it (the last 200 lines), so a measurement begun with the
episode already playing still has how the file and the device opened. a jump
within a file — a click on the timeline, the skip keys, a chapter — is gone
to by the thread that reads ahead: the jump comes back at once, and a moment
of silence is heard until the new place is there. a place the file cannot be
taken to is said in the measurement (`ton: sprung nach … ging nicht`), and
it plays on where it was.

the radio says what it does as well: `radio: host/…/end · verbunden` when a
station answers (`· wieder, 2. versuch` when tuned in again), `radio: … 2 s
polster nach 0.3 s da, es klingt` once the first two seconds have come,
`ton: 0.4 s stille, es kam nichts nach · gewartet, bis wieder 2 s da waren`
when the network let it run dry, `radio: … kommt langsamer an, 80 von 128
kb/s` when the sound comes in slower than the station's bitrate for five
seconds (and `kommt wieder schnell genug an` once it does again), `radio: …
abgebrochen nach 340 s, neu verbinden in 2 s` and `radio: … ging nicht auf:
…`. the station's address is written without what follows `?` or `#`.

### the log

much of what kessler does happens out of sight — a scrobble four minutes into
a track, years written into files by a run through musicbrainz, a transfer to
the ipod — and the status line says each of those once, for a few seconds. the
log is the rest of the time: every such thing with when it happened, newest
first, in the fourth column. `t` opens and closes it, and so does a click on
the status line; `w` swaps the queue back.

what goes in: every scrobble by artist and title, those sent late too, and
anything else last.fm says, tags edited by hand (which tracks, which fields),
years and genres from musicbrainz and how the run ended, covers put on
records, the ipod plugged in, ejected and pulled out and what was sent to it,
what a search about an artist brought or why it could not be asked, a scan that
found new or changed tracks — and, under its line each track it read again,
with what came out different („aktualisiert: artist – title: jahr 1999 →
2001, genre leer → jazz") or, where nothing did, why it was read at all: the
file is newer but says the same, its record's cover has not been looked for
yet, or it has neither artist nor album and is read every time (up to 200
such lines a scan) —, music added, a folder taken out, lists made, renamed,
deleted and added to — and, the podcasts: followed and let go of, episodes
fetched, files deleted by hand or after so many days, episodes archived, new
episodes come in (which podcast, how many), a feed or an episode that could
not be had, the podcasts saved or read in. `iphone` has titles made ready for
the phone and fetched by it, and a phone paired; `abgleich` the stations and
podcasts that came from another device or were removed there, and why a look
went wrong. a feed, last.fm or the sync file that cannot be had is said once,
until it works again. in the podcasts' view, `t` shows
the log in the queue's place. the last 1000 entries are kept in `log.txt`
beside the library's database, one line each — so what was scrobbled
yesterday is still there today. the head counts the entries shown, without the
kinds left out in the menu. with the pointer on it, the
count turns into `leeren`, which empties the log and the file.

### lists

the lists live in the **fourth column**, taking turns with the queue: `u`
swaps them in, `w` swaps the queue back. their
names stand at the top — each with its length, and `neue liste…` at the foot
— and under them the list that is open, to be read, filled and rearranged.
above them, set apart and muted, stands `zuletzt hinzugefügt`: the one list
nobody made, the library's newest tracks — the same ones as the `zuletzt hinzugefügt`
row, and the same ones the ipod keeps as a playlist. a click puts the first
column on `zuletzt hinzugefügt`, a double-click plays it; it cannot be edited, and the
keyboard's walk through the lists passes it by.
with the column `navigation`, the row `listen` under the navigation items opens
and closes them here as well.
a click on a name opens it there; the three columns to the left go on being
the whole library, so putting a list together is browsing with one hand and
dragging with the other. a double-click plays the list.

the queue itself stands on the ground like the other three columns, with no
field behind it. what has been played is faint, what plays is in the accent
(its artist in the receded accent, chosen or not, unless the keyboard's marker
is behind it), what is still to come — title and artist alike — is in the
second tone: three
colors down the queue. its head says how much is still to come — `noch 81` —
rather than how long the evening has been.

**the device, looked at.** it opens with `ipod` in the header (the device's
own name is in the column), in the accent while the columns read the
device, which also reads the device in the columns — clicked again, both go
back. the column says it all and ejects. the fourth column then shows the device instead of the queue, the log
or a list: a small player at its head, seen face on, set in the same dots and
the same accent as the covers. over it the pointer is a hand: dragged, the
player turns with it like a ball under the hand, every way, as quick look
turns a model on the mac — whichever way it stands, the side under the hand
goes where the hand goes, and going round in circles rolls it. let go, it
stays as it is for two seconds and then turns back face on, the short way
round, easing in and out. while a sync writes to it, it spins about the
screen's upright, a turn every four seconds, and turns back face on when it is
done. its screen is dark glass with a band of light mirrored in it that slides
across as the player turns. the column's head says `ipod`, then the device's
own name after a dot. under the picture what can be read off it — its name,
model and serial number, tracks, records, artists, playlists, how long it all
plays, the formats, when its database was last written, and how full it is, as
a bar in the timeline's language: the music in the ink, anything else on the
disk in gray. then what the library has that the device lacks, and what of
that this model could not play; `synchronisieren…` opens the same transfer a right-click does, and `auswerfen` is there
too.

**renaming it.** `name` stands first; clicked, it is a field in place, the
name marked, so the next key replaces it: enter writes it, escape leaves it.
the name is the one the ipod goes by itself — under settings → about, and the
one kessler shows for it everywhere; it is the name of its master playlist.
the database is backed up first, as for a sync. the volume keeps its own
label: that one you rename in the finder or the file manager. a device whose
master playlist has no name is shown by its volume's.

**tidying up.** `aufräumen` — menü → ipod, where it asks before it does it, or
in the ipod's column while ⌥ (alt) is held — takes off
the files in the ipod's music folders that its database does not list: what a
sync broken off before its database was written left there, taking room and
showing nowhere (`12 unbekannte dateien entfernt (340 mb)`). never while a
sync runs, and nothing on an ipod without a database.

**a report.** menü → ipod → `bericht`: `speichern`, or `bericht speichern` in the
ipod's column while ⌥ (alt) is held — some linux desktops keep alt and a click
for themselves, and there only the menu's works — writes `kessler-ipod-report-<date>.txt` to the desktop (the home
folder where there is none) and shows it in the file manager; the menu says where
it went. it is there for an ipod kessler does not write to as well. it says what the
device will make of its database: whether the master playlist carries the five
indices the menus are built from, which artists and albums would stand more
than once without them, names that differ only in case, accents or spaces,
tracks without a file and files without a track, play counts waiting, backups,
and what the next sync of the whole library would do. a spelling
only tracks the library does not have use is marked `(only on the ipod)`, the
menus say when the indices make the order of the master playlist beside the
point, and each track whose tags the next sync would change is listed with the
fields, as the ipod has them and as they will be. it names artists and albums
and nothing else of the library — made to be sent along when something on the
ipod looks wrong, in english whatever language the window speaks.
`kessler ipod report` prints the same.

**the track list in the master playlist's order**. the menus are built from
indices that name each track by its place, and a place in the track list and
in the master playlist are the same on every ipod itunes writes. kessler wrote
the master playlist in the artists' order and the track list in the order
tracks came, and a 3g read the places the other way: artists twice and out of
order. now both lists go out in one order; a device written before is written
again by the next sync (`menüs · neu ordnen`), and the report says `track list
in the master playlist's order: yes` or `no`.

**laid out as libgpod lays it out**. the master playlist carries, after its
name, the long column mhod (type 100) itunes and libgpod write, then the five
indices in libgpod's order — title, artist, album, genre, composer — each with
its jump table, whose letters are worked out as libgpod does. a device written
otherwise is written again by the next sync, and the report says `not in
libgpod's order`.

**sorted as itunes sorts**. the indices put names beginning with a letter
first, then those beginning with a digit, numbers compared as numbers, marks
before the first letter left aside (`(((microwaves)))` under m), and an empty
name last. a 3g whose artist index began with the one track without an artist
showed no artists at all.

**one spelling for one name.** the library takes `Qluster` and `qluster`, or
`Amon Düül` and `Amon Duul`, for one artist and shows her under the spelling
most of her tracks carry. the ipod compares names as written and lists each
spelling as an artist of its own, her records split between them. so every
artist, album artist, album and genre goes onto the device spelled the
way the library shows it (the most frequent spelling, ties alphabetically),
also when only a selection is sent; tracks already there in another spelling
are retagged by the next sync. the files keep their own spellings. every
name goes on composed — `ü` one character, not `u` and its dots, as a mac
often takes them apart in file names — which an older ipod draws properly,
and either form on the device counts as the same name. the same
goes for tracks only the device has: their artist, album
artist, album and genre are spelled as the library spells the name, or tidied
where the library does not have it, and nothing else of theirs changes (the
device column says `schreibweisen · n angleichen`). an album or a genre on the
ipod of spaces alone is cleared where the library has none. a track on the
ipod that two of the library's find — one song in two releases, another year
and number — is left as it is while one of them agrees with it, rather than
given the other's tags at every sync.

**zuletzt hinzugefügt, on the device.** every `synchronisieren…` also keeps
a playlist of that name on the ipod: the library's newest tracks, as many as
the `zuletzt hinzugefügt` row shows at first (80), newest first. it is written whole in
place of the one before — same playlist, new contents — and only when it has
changed; the column says `aktuell` or `nicht aktuell`, and
`synchronisieren…` is offered for a list that is out of date even when no
track is missing. it is known by its english name too (`recently added`), so
switching the window's language does not leave two of it behind. your own
lists are not sent; the device's own playlists are kept as they are.
`schliessen` in the column's head gives it back to the queue. the figures
are worked out once when the column opens, and again only when the device
changes.

**putting one in order**: the open list's head carries its name and length,
and under the pointer the word `schliessen`, which closes it (the names
stay). `schliessen` on the `listen` head closes the whole column; `w` shows the
queue. the queue is not disturbed by any of this and not emptied — it is
still there, still playing, just not what that column is showing.

what you can do in it:

- **drag a row** to another place in the list — a hairline in the ink shows
  where it would land,
- **drag tracks, a record or a name in** from the columns beside it, at the
  place you drop them. a picked row or record carries everything picked with
  it — after `⌘A`, the cover of any record carries them all,
- **take a row out** with `Backspace`, or its right-click → `aus der liste`;
  the file is not touched,
- **double-click** to play the list from that row on.

every one of those is written to the list the moment it happens. there is no
saving step and no `sichern` — a running order with a save on it is a running
order somebody loses.

the queue is still the other way in, and still worth it when what you want to
keep is an evening that already happened: right-click a list →
`in die warteschlange`, rearrange, then right-click the queue →
`als liste sichern…`.

**getting to them**: `u` brings them in (and opens the list that was open
last time); `Shift+u` opens the first list, and each press after that the next
one and round again. from the track list, `l` or `→` steps into the names, and
`j`/`↓` walks on down into the open list. `Enter` on a name plays that list,
`Backspace` asks whether it should be deleted.

**making one**: click `neue liste…` or press `Enter` on it, and the row turns
into the line you type the name in — `Enter` makes the list, `Esc` or a click
anywhere else lets it go. the new list opens under the names straight away,
empty and ready to be dragged into. tracks dropped on `neue liste…` start a
new list made of them. renaming works the same way, in the list's own row.

the other way, when you already have the music in hand: right-click tracks or
a record → `in eine liste…`, which asks for a name — typed in the lists, as
above — and suggests the record's or the artist's. adding to one without
opening it: drag tracks, a record or a name onto its row — the row lights up
and says which list it is. renaming and deleting are on the list's own
right-click; deleting asks first, and says what it does not take with it (the
music).

lists live in the library's database, next to the tracks. they are not written
to disk as `.m3u` files yet, and the ipod's own playlists are read but not
shown.

### adding music

a folder is taken out again by clicking its row — the path, under the pointer,
offers `entfernen` at the far right — and then answering the `ordner
entfernen?` that opens under it. taking a folder out takes its tracks out of
the library with it, which is further than one stray click on a row should go.

drop files or folders on the window, or use menu → musik → `musik
hinzufügen…`. everything lands in the first configured music folder as
`artist/album/nn title.ext`, filed by its tags rather than by the folder it
came from, and is read in exactly as a scan would read it. copying is the
default; `dabei: verschieben` moves instead. nothing is ever overwritten.

on macos a third line reads `und an music.app: ja | nein`, off by default.
switched on, every batch kessler files is also handed to music.app —
`osascript`, `tell application "Music" to add {…}`, one script per hundred
files, which is the sanctioned way in: music's own database is undocumented,
and writing to it is how a library gets broken. music only knows what has been
added to its library, so a file lying in `~/Music` is not in it; this is what
puts it there.

two things to know before switching it on. with music's own "copy files to the
music media folder when adding to library" **on**, music makes its own copy and
the same music is on the disk twice — switch that off in music's settings and
both programs point at the one file. and the hand-over happens when kessler
files something; music already in the library from before is not sent
retroactively.

### the right-click menu

it lies over the rows on the search field's plate, with a faint shadow in the
scheme's own color — its ground taken down towards black, wide and soft and falling a little
below it, as the menus of the system's own apps have it; the row under the
pointer takes the darker marked tone.

under a track's entries — in the track list, the queue and an open list —
its last row is five stars: as many lit as the rating, or, under the
pointer, as far as the pointer is; a click rates to that star, a click on
the star the rating already ends at takes it away. it rates the rows picked,
all of them where several are, and never more than those; the stars stand
lit where they share a rating.

### where a file is

right-click a track, a record, a row of the queue or a row of an open list →
`im finder zeigen`: the file manager opens on the folder with the file
selected in it. a record shows its first track, which is its folder; several
selected tracks show the first of them. on macos that is `open -R`. on linux
the entry reads `im dateimanager zeigen`, and asks whichever file manager is
installed through the one interface they all answer —
`org.freedesktop.FileManager1` over d-bus, which nautilus, dolphin, nemo,
caja and thunar speak — and where none does, opens the folder with
`xdg-open`, without the file picked out. on windows it reads `im explorer
zeigen` and is `explorer /select,`. a file that has gone since the last scan
is said to be gone rather than opening an empty window.

### the typeface

the window is set in the faces of the `fonts/` folder, one family to a
subfolder: regular, bold, and a mono cut for the figures. **menü →
darstellung → schrift** steps through them (`[ui] typeface`, the family's
key), and with ⇧ held the other way. the rest of the machine is offered only
when asked for, below. unset, it is **muto** where the build has it, else
**asap**; where neither is there, the first family in the folder. asap
chosen in the menu is kept by its name so it stays.

**asap** (omnibus type, version 3.002) comes with the repository, free under
the sil open font license, unchanged, as one variable file in `fonts/Asap/`.
every weight of it sets every letter in the same width, so a name turning
bold does not grow and nothing beside it moves. with a face like that, a name
in a list thickens over a tenth of a second when its row is chosen, and thins
again when it is left, rather than switching cut in one frame: the window
asks the face for the weights in between (regular 400, bold 550, in twelve steps). a face without a weight axis switches as before. its figures are of
one width as they are.

asap also has a width axis, from 75 to 125: **menü → darstellung → schrift →
breite** (`[ui] font_width`, 100 is the face as drawn) sets the whole window
narrower or wider. a first start opens at 85 (at 75, the narrowest). the
slider is there only for a face with that axis, and the width is taken when
the hand lets go.

a face with a weight axis — asap — has a second slider beside it,
**gewicht** (`[ui] font_weight`, 400 is the face's regular). it sets how
heavy the regular is drawn; the bold goes along two hundred above, so a
chosen name stands out by the same step at every weight, and the japanese
behind the face follows both. on a light ground both are set 80 heavier than
the slider says: light words on a dark ground spread a little into it and
dark ones on a light ground thin, so the same weight reads lighter there.
the faces are as wide at every weight, so nothing moves when the scheme
turns from dark to light.

**alternativen** under schrift lists every letter the face in use can draw
another way, each on its own row: `klein a`, `3` (the capitals' alternates
not, the window sets everything small; nor, what has no letter or figure
under it — æ ŋ, © ® ℗, №, the arrows) — with the feature it comes from
beside it (`ss01` …, `zero`); a click turns it on or off, bold is on, and
the faces are installed again at once. two rows for the same letter or
figure — muto's 0 with a slash (`zero`) and with a dot (`ss10`) — are one or
the other: turning one on turns the other off. a feature that redraws
several letters (muto's `ss04`: a, m, n, v, w and v, w) is a row for each,
so each can be chosen alone; accented forms go with their letter. the choice
is kept for each face apart, in `[ui] font_sets` (`asap = ["ss01:g"]`, `muto
= ["ss01:a"]` from the first start: asap's single-story g, as it always
drew and muto's open a, its two-story g). folded, the row says what is on.
egui sets text with a face's default features — its ligatures and kerning —
but cannot be asked for a stylistic set, so kessler writes the face's
character map anew when it loads it, pointing each chosen character at the
drawing the face keeps behind the feature. an alternate of an alternate is
offered as one of the plain letter: muto's dotted zero is `ss10` on the
slashed zero that `zero` makes, and stands as `0 · ss10`; with both on, the
dotted one is drawn. the ligatures are no row: egui joins them itself,
always — ff, fi, fl, ffi, ffl, and in muto -> and <- as arrows and (c), (r),
(p) as ©, ®, ℗. in muto the labels — the small tracked heads and words about
the interface — are always set with the open a (`ss01`), whatever
`alternativen` says for the rest: kessler gives the face a character of its
own for it and sets a label's a with that. the figures — times, lengths,
counts — are set as on the iphone (unreleased): in muto, in the cut of the words, with
its tabular figures (`tnum`), each figure as wide as the next, so a column
of them lines up and a running time does not jitter. in another face they
stand in its mono cut, which always has its open zero (`ss10`; muto mono's
plain zero is slashed), whatever `alternativen` says.

changing the face takes what goes with it at once — its tracking, its square
ends, the labels' open a.

`hinting` under schrift (`[ui] font_hinting`) says how the letters are
fitted to the screen's pixels: `voll` (the default, egui's own: stems
snapped to whole pixels), `leicht` (only heights snap, the shapes across are
left as drawn) or `aus` (the outline as the face draws it, as a pdf shows it
— softer at small sizes, but no letter bent out of shape: in muto at label
size the h could come out oddly).

`trennzeichen` under schrift (`[ui] fact_comma`) says what stands between the
facts on one line — `2018 · jazz` (the default) or `2018, jazz`.

**junicode** (peter s. a config still naming it gets asap. a stylistic set
that redraws most of the alphabet is still one row under `alternativen`
(`ss06:*`), not a row a letter.

in muto the labels — the heads of the columns and of the menu's sections,
the controls along the top — are tracked a touch less than in asap, 75 % of
it: its letters already stand further apart. and a record heading's line
under the name stands closer under it in muto, 0.84 of a row rather than a
whole one: muto's small letters are short beside its capitals and figures,
and the full row looked like a gap. in muto everything at the small size is
set as on the iphone (unreleased), in the cut of the words — the controls along the top,
the small heads, the log, the small figures, the playing title among them
too, which elsewhere is bold.

muto is set as on the iphone (unreleased), in two rows under **menü → darstellung → schrift**, beneath `schriftart` (which picks the family, where there is more than one; up to eight stand side by side, more are stepped through, `shift` back):

- `schrift` (`[ui] muto_cuts`): `automatisch` (the default: muto screen and
  medium on a dark ground, regular and bold on a light one — light type on
  a dark ground reads heavier, so it takes the lighter cuts drawn for
  screens), `regular, bold` (regular for the words, bold for what stands
  out) or `screen, medium` (screen for the words, medium for what stands
  out), each always.
- `schnitte` (`[ui] one_cut`): `einer` (the default: one cut sets
  everything, and what stands out does so by its tone alone) or `zwei` (what
  stands out takes the second cut of the pair).

a settings file from before these rows keeps the pair it named, or regular
and bold, with two cuts. the app icon's k stays in bold whatever is chosen.
the rows are there only while the window is set in muto and `fonts/Muto/`
holds the screen cut.

**muto mono** is the monospace on offer after muto under schrift: out of
`fonts/Muto/` it is muto's mono cut, lent to a family of its own. it is
gone, and a config naming it opens in asap. it has no arrows; those come
from asap, which stands behind every other face for the marks it lacks.

**capitals**: with ⌥ held, under schrift, a row **groß-/kleinschreibung**
turns them on (`[ui] capitals = true`, off; on the page `schrift`). the names from the files, the
stations and the podcasts then stand as they were written — `Boards of
Canada`, `NTS 1` — instead of all in small letters; the window's own words
are written small in the first place and stay so. while it is on the row
stays.

**systemschrift**, one more step of schrift, always there: the face the
system sets its own interface in, read where it lies — on a mac san
francisco, on linux the one gnome is set to (ubuntu sans on ubuntu), else
fontconfig's sans; its bold where the system has one, or from its weight
axis. the window still opens in muto.

**the machine's own faces**, for trying out: with ⌥ held in the menu, a row
**systemschriften** shows under schrift. turned on (`[ui] system_fonts =
true`), schrift steps on past the folder's families into the ones installed
on this machine — on a mac `~/Library/Fonts`, `/Library/Fonts` and
`/System/Library/Fonts`; on linux `~/.local/share/fonts`, `~/.fonts`,
`/usr/local/share/fonts` and `/usr/share/fonts`. each file is asked for its
family name, weight and slant: the upright face nearest 400 is the regular,
the one nearest 700 the bold. collections (`.ttc`) and faces without the
latin letters (symbols, emoji) are passed over. while it is on the row
stays; turned off with one of them set, the window goes back to asap.
nothing of these faces is copied anywhere.

**muto and muto mono**, where they are installed on the machine (in the same
folders), are offered under schrift without ⌥, after asap: muto sets its
figures in muto mono, and both are set a size down, fourteen for fifteen.
only files with „muto" in their name are looked at, so this costs nothing at
start. read where they lie, nothing of them is copied.

**muto** comes with kessler again in `fonts/Muto/` (regular and bold of muto
and of muto mono), where the build has it: rade matic licenses it to travel
with kessler — in the program, the.app and the packages — and to be used
there, and nowhere else: not taken out and installed or used elsewhere, not
passed on alone or in other programs, not changed or sold. muto is not under
kessler's gpl-3.0; its terms are in `fonts/Muto/LICENSE-muto.md`, and listed
under über → lizenzen. a copy built without the folder simply has no muto to
offer.

asap took its place.

the transport's shuffle and repeat are built by the window out of a face's
arrow, and repeat-one is a ring with a „1" in it, drawn in the same stroke.
for a face with no arrow at all the window builds all five out of its
hyphen.

a face with an arrow but no shuffle or repeat has those two built out of its
own arrow — its stem, its head and the thickness of the head's arms measured
off the drawing and set again: two lanes that cross for the shuffle, the
lower one broken where it passes under the other, and two lanes turned into a
loop for the repeat (`src/gui/glyphs.rs`, `compose`).

a folder holding none of them offers whatever it does hold. to try another
face, use the machine's own faces below ⌥.

```
fonts/M PLUS 1 Code/MPLUS1Code-Variable.ttf     (in the repository, for japanese)
fonts/Asap/Asap-Variable.ttf                    (in the repository)
fonts/Muto/MutoRegular.otf … MutoMonoBold.otf  (only within kessler; not in the public repository)
```

every build — `make-app.sh` with or without `--share`, and the linux packages
— carries only these.

`bundle/make-app.sh` copies that folder into `kessler.app/Contents/Resources`,
so the finished application carries its own typeface and can be moved anywhere.
`[ui] font_dir` points somewhere else if the folder lives somewhere else. with
no folder at all the window falls back to egui's built-in face, which looks
wrong on purpose — a bold cut is the only selection signal in this design, and
without one the interface goes quietly flat. the menu says so when it happens.

a face the chosen one has no glyph for — a japanese title, say — is drawn in
m plus 1 code (m plus rounded 1c before), which comes with kessler (sil ofl,
like asap) as one variable file. a bold title stays bold through its
japanese, at the weight the window's bold is drawn at, and every weight of
it is one width — so a japanese name thickens with the rest of its row, as
asap's do, and nothing moves. behind muto and muto mono, which have no
weight axis, its regular is set at 520 rather than 400, where its strokes
are as heavy as theirs. it is set a little smaller than the chosen face, so
that a kanji stands just over that face's capitals — a kanji fills its
square, a capital does not — and a japanese title is no taller than a latin
one beside it; and lifted a little, so a kanji stands on the latin baseline
rather than reaching under it, as a japanese face draws them. it is not offered as a typeface of its own. what it lacks too
— korean, the rarer chinese — falls to whatever the machine has; `menü →
darstellung → ersatzzeichen` names the face, and `[ui] font_fallback` points
at a different one in place of both.

emoji in titles, chapters, names and show notes are drawn in the text's own
color, as on the iphone (unreleased): the picture comes from the machine's
emoji face (apple color emoji on a mac, noto color emoji on most linux
desktops) and only its light and dark are kept — on a dark ground its light
parts carry the ink, on a light one its dark parts. flags, skin tones and
joined emoji are one picture each. the same face stands in for signs no other
face has, such as ☎. where the machine has no emoji face, an emoji is an
empty box; on linux, install one (`fonts-noto-color-emoji` on debian).

the fallback faces are mapped from their files rather than read into memory:
only the parts the window's glyphs come from are loaded, and the system can
drop them again. on a mac the machine's face is usually arial unicode, some
23 mb, so this keeps about 30 mb out of kessler's own memory.

## an application you can double-click

```
./bundle/make-app.sh                 # builds ./kessler.app
./bundle/make-app.sh /Applications   # or straight into applications
./bundle/make-app.sh --share         # dist/kessler-<version>-macos.zip and .dmg, to pass on
```

the `.dmg` opens on a drawing by felix h-w: a cream ground, the arrow from
kessler to applications and two dogs on a seesaw — in 公園 hell's colors the
ground, the drawing in its receded accent and the words in its three tones
(a disk image has one picture for light and dark alike); cream and blue
before — and in the top left corner `kessler`, the version and the commit as
the menu's head says them. kessler.app stands at the top right, the link to
applications at the left under the arrow, 80-point icons, no toolbar. the
window opens 680 × 700 points, the picture's size; the cream goes on past it
(to 2000 × 1300), so a larger window — or a tab, where the finder is set to
open them so (system settings → desktop & dock → prefer tabs), and a disk
image cannot say otherwise — shows no white beside it. the picture is
`bundle/dmg/background.png` and `background@2x.png`, made from the scans in
`bundle/dmg/` by `bundle/make-dmg-background.py`; `make-app.sh` writes the
version into it with `bundle/dmg-stamp.swift`, joins the two sizes with
`tiffutil` and has the finder set the window up (the first time macos asks
whether the terminal may steer the finder). where swift, `tiffutil` or the
finder are not to be had, the plain image as before. the steps live in
`bundle/dmg-dress.sh`, which `notarize.sh` uses too. an image of the same
version still open from the last build is ejected first; the finder is given
up to 20 seconds to see the new one and up to three tries to dress it; when
another disk of the same name is still mounted, the build says so and stops
instead.
`KESSLER_REQUIRE_DMG_BACKGROUND=1` makes `notarize.sh` stop rather than sign
and notarize a dmg without the picture.

github builds the same and hangs the `.dmg` and the `.zip` on the release of
the version: by itself when a merge into main raises the larger part of the
version, and by hand whenever it is wanted — actions → `mac package` → run
workflow. whether the version rose is asked on a linux runner first.

**to give it to somebody else, use `--share`**: it carries the same faces
as the app built for your own mac, checks the bundle for anything else before
it packs it, builds for apple silicon and intel in one binary, signs it ad hoc
and zips it with `ditto`. the other mac has to be told once that the app is
fine, since no developer signed it: unzip, drag `kessler.app` into
applications, then right-click → open, or system settings → privacy &
security → open anyway. `xattr -dr com.apple.quarantine /Applications/kessler.app`
in a terminal does the same.

**signed and notarized**: `./bundle/notarize.sh` after `--share` (or
`./bundle/notarize.sh --build` for both) signs the app with a developer id,
sends it to apple's notary service, staples the ticket to it and packs the
zip and the dmg again, the dmg signed and notarized as well — a mac that
downloads them opens kessler without being told it is fine. it needs an
apple developer account and two things set up once on the mac that signs,
both described by `./bundle/notarize.sh --help`: the „developer id application"
certificate in the keychain (`KESSLER_SIGN_IDENTITY`) and a notary profile
(`xcrun notarytool store-credentials`, `KESSLER_NOTARY_PROFILE`,
`kessler-notary` by default); nothing secret is in the repository. the dmg
then goes to the release `mac` of the public repository (with `gh`, logged
in); `--no-upload` or `KESSLER_UPLOAD=0` leaves it on the mac, for a script
that uploads it itself, and an upload that fails is said and left at that —
the signed and notarized files are in `dist/` either way. it runs
under the hardened runtime with one entitlement, apple events
(`bundle/kessler.entitlements`), which the import into music needs; it
refuses a bundle with a licensed face that may not be passed on; muto goes
along under its own license. for this the app is called `de.windparksoft.kessler`:
after the first build under the new name macos asks once more for the
permissions it had (controlling music); the settings and the library do not
hang on the name. the notarized disk image then goes to the release `mac`
of the repository as `kessler-macos.dmg`, replacing the one before — a
pre-release, so it never counts as the newest version — and one link always
gives the newest notarized copy:
<https://github.com/radiorauschen/kessler/releases/download/mac/kessler-macos.dmg>.
that wants the github cli (`gh`), logged in with the right to write to the
repository; without it the upload is left out and said so. `--no-upload`
keeps the disk image on the mac, and `KESSLER_RELEASE_REPO` names another
repository.

the icon is a k on a tile. the one that ships — and that the system shows
before kessler runs — is muto bold's k, white on black
(`bundle/make-icon.py` falls back to asap where muto is not there, as in the
public repository). once the window is up it draws the icon again itself, in
what the window is dressed in: the k in the typeface it is set in — for
asap, or any face with those axes, at the same 700 and 85 whatever the
window's own width and weight, so the k does not change as the app opens and
closes; for another face its bold — in the scheme's accent, on the scheme's
ground — or, where the scheme's ground is a gray that left a dock of these
icons washed out, a color of the scheme's own: its marker where that is
more colorful and the k stands on it (fx, pc 98, towns, koen,
カレー屋, ochsenblut, rgb hell, zeitvogel), else the gray tinted in one
of its hues, so no two schemes' icons come out alike (adwaita dunkel,
soulseek, 68000, runebending, wilder mann, lehmgefach dunkel); paysage
d'hiver's night takes its marker's dark gray, or the running app would be
the closed one's white k on black —, as tall as the shipped one shows (0.48 of the tile on every desktop —
the mac's, gnome's, kde's — as macos 26 draws the layered icon; set
a little finer, as on the iphone, unreleased) and
centered halfway between its outline and its weight, across and down, so its
stem does not pull it to the left nor its bowl and legs down, and again whenever the scheme or the typeface changes
(`src/gui/appicon.rs`). on a mac that is the dock icon, handed to the
application directly; on linux and windows it is the window's icon. the
licensed faces never go into the shipped icon — only the window draws them,
on the machine they were bought for.

**menü → darstellung → icon** (`[ui] icon`) says what stands on the tile, on a
page of its own with each as a small picture in the colors it will have — the
same ones, under the same names, as kessler on the iphone (unreleased): `buchstabe`, the k
as above and the default; `zeichnung 1`, the face from the drawing under
`über`, over the whole tile and in the accent as the k is; `schriftzug`,
„kessler“ whole, in muto medium and the scheme's ink, 0.77 of the tile wide.
all of them stand on the same ground in one scheme, and change with the scheme
and with light and dark. with `zeichnung 1` the menu's head shows the face in
place of the k too. it is the running app's icon: before kessler starts the
system shows the shipped k. a name the config does not know is the k.

a development build has `version` there as well: the name with the version
number under it, in muto mono medium with its open zero and as wide as the
name, in the scheme's third tone — its second where the third is too faint to
read on a tile (less than 3 : 1 against the ground) —, to tell which build is
running.

the icon style under system settings → appearance (macos 26) is followed
while kessler runs, asked every few seconds since the system tells no one
when it changes (`AppleIconAppearanceTheme`): dark, the dock icon is only
the k, in the accent of the scheme's dark half, on the gray the system lays
under its dark icons, a little lighter at the top (0x212121 to 0x0f0f0f, as
measured off apple's own in the dock) — as kessler on the iphone (unreleased)
shows it — or the face, in that accent, or the name in the dark half's ink;
clear or tinted, the window gives the dock back the bundle's
icon, for the system to draw in that style, and draws the others itself, white
on that gray, since the bundle holds only the k. automatic goes dark with the
interface.

the tile takes the desktop's shape: the mac's (below) everywhere but on gnome,
where it is adwaita's rounded square standing on a lip a shade darker than its
face, and on kde, where it is breeze's square, nearly the whole grid, the
corners only just turned. the window asks `XDG_CURRENT_DESKTOP`, and
`install-linux.sh` does the same to put the right one in the icon theme.
`bundle/make-icon.py` draws the shipped ones (pillow, cairosvg, fonttools);
run it only when the icon changes, since its output is committed. a test
looks at what shipped: a white k on black, in every shape.

it ships as two icons, and each system takes the one it understands:

- **`bundle/icon.iconset`** — the flat one, for everything before macos 26.
  its shape is not a rounded rectangle but one with quarter-superellipse
  corners, which leave the straight sides with no jump in curvature — that
  break is what makes a foreign icon look foreign in the dock — on apple's
  grid of 824 units in a 1024 canvas, with the current macos's rounder
  corners: each reaches 35 % of the tile along its sides, at a power of 2.9. dressed as the dock's other icons are:
  its edge a thick piece of glass: the light caught on the edge facing the
  upper left and, more weakly, on the edge opposite, where it leaves the
  glass; a dark line a little further in for the glass's thickness; and a
  broad soft swell lit on the same two sides and shaded on the others. under
  it a soft shadow (12 units down, 14 soft, a third black — as light as the
  system's own apps cast in the dock). the ground inside the edge stays one
  color and the k stays flat. the icon drawn while kessler runs, in the
  scheme's colors, is dressed the same way. `logo.svg` stays flat.
- **`bundle/kessler.icon`** — the layered one, for macos 26 and after, in
  apple's icon composer format: the black ground and the k, one look for
  light and dark; the system makes the clear and tinted looks out of the same
  layers. no glass on the k: glass would round and shade it. `make-app.sh` hands it to `actool`, which needs xcode 26 or later —
  with only the command line tools installed that step is skipped and 26 falls
  back to the flat icon. it opens in icon composer to look at or adjust;
  re-export it over either `bundle/*.icon` or `*.icon` in the project root and
  the script finds it and names the plist key after the file.

started outside a bundle (`cargo run`), the window hands the dock the flat
icon at the start, and then its own, as from the bundle.

a `.app` is only a folder with a fixed shape — the binary under
`Contents/MacOS`, a plist saying what it is called, an icon — so the script
compiles nothing that `cargo build --release` did not already compile. it only
assembles it.

launched from the bundle, kessler leaves the dock icon to the bundle's own
`.icns` until it has drawn its own. it knows which case it is in
from its own path: nothing but a bundle puts an executable in
`….app/Contents/MacOS/`.

the result is unsigned, which is fine for something you built yourself — macos
only demands a signature from software that arrived over the network, and a
local build carries no such mark. copying the `.app` to another mac would get
it stopped; that needs an apple developer certificate.

### closing the window on a mac

the red button puts the window away and the music plays on, the way
music.app does it: the whole program is hidden, as ⌘h would, and a click on
its dock icon brings the window back as it was left. ⌘q, `q`, or „beenden" in
the dock's menu end it. elsewhere the button ends the program, which is what
it means there.

## on linux, and on a raspberry pi

there is no bundle to build on linux: an application is a line in the start
menu, an icon in the icon theme, and the binary they point at.

```
./bundle/install-linux.sh              # build, then install
./bundle/install-linux.sh --no-build   # install what is already built
```

writes `~/.local/share/applications/kessler.desktop`, the icon at every size
it was drawn at into `~/.local/share/icons/hicolor/`, and a link
`~/.local/bin/kessler`. nothing needs sudo. the entry points at
`target/release/kessler` in the project rather than at a copy, so the
typefaces are found beside it and the next `cargo build --release` is what
the menu starts. the window calls itself `kessler` (the wayland app id, the
x11 class), which is how the task bar puts the icon beside it.

**a raspberry pi, ready built** (a pi 4 or a cm4, raspberry pi os 64-bit
with the desktop — `uname -m` says `aarch64`; bullseye or later). github
builds kessler for the pi and hangs it on the release of that version, so
nothing has to be compiled on the pi:

```
gh auth login                                  # once
gh release download --repo radiorauschen/kessler --pattern '*linux-arm64*' --clobber
tar xzf kessler-*-linux-arm64.tar.gz           # makes kessler-linux-arm64/
cd kessler-linux-arm64 && ./install.sh         # the start menu entry and the icon
```

an update is the same first three lines in the same place: the folder has no
version in its name, so the new package lands where the menu entry points.
`install.sh` only has to run again if the folder moves.

**an ordinary linux pc** (x86_64, any distribution from about 2020 on — glibc
2.31) gets the same, as `kessler-<version>-linux-x86_64.tar.gz` next to the
pi's on every release: `--pattern '*linux-x86_64*'`, then `./install.sh` in
`kessler-linux-x86_64/`. without access to the repository, the file itself
can be passed on — unpacked anywhere, it works.

`bundle/make-linux-package.sh` is what builds them — anywhere with rustup,
python and curl, a mac included: it fetches zig, `cargo-zigbuild` and, where
there is none, pkg-config (pypi's `pkgconf`, ready built — homebrew builds
its own from source and fails on a mac whose compiler is out of date)
into python's own folder for the user, links against glibc 2.31 (so
the result starts on raspberry pi os bullseye, ubuntu 20.04 and everything
after them) and against an old alsa, and packs the program, the free
faces with their licenses, the icon and `install.sh` into
`dist/kessler-<version>-linux-<arch>.tar.gz` — `arm64` by default, `x86_64`
when asked (`./bundle/make-linux-package.sh x86_64`).

`bundle/install-linux.sh` in a clone builds instead, and says so first when
rust or the alsa headers are missing rather than stopping halfway.

**or built on the pi itself:**

```
sudo apt update
sudo apt install -y git build-essential pkg-config libasound2-dev libxkbcommon-x11-0 ffmpeg
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source ~/.cargo/env
git clone https://github.com/radiorauschen/kessler ~/kessler
cd ~/kessler && ./bundle/install-linux.sh
```

the release build optimizes the whole program at once, which on a pi takes
the better part of an hour and, at the end, a long quiet stretch while it
links — `top` in a second terminal shows `rustc` or `ld` still busy. if it
stops with `killed`, give it more swap (`CONF_SWAPSIZE=2048` in
`/etc/dphys-swapfile`, then `sudo systemctl restart dphys-swapfile`) and run
it again. afterwards, `git pull && cargo build --release` updates it.

ffmpeg is there for the ipod: on linux it does every conversion that
`afconvert` does on a mac.

the folder and file pickers on linux are the desktop's helpers — `zenity`,
`kdialog`, `yad` or `qarma`, the first one installed. a lean desktop, a
wayland compositor such as labwc or sway on its own, may have none of them.
then menu → musik → `ordner hinzufügen…` and the sync folder under
allgemein → über cloud-ordner abgleichen open a field in the menu instead: the path typed in
(`~` is the home folder), `tab` fills it in as a shell does, `enter` takes
it, `esc` cancels. the other pickers — a cover, a station's picture, a list
of stations, music to add — say at the foot that no dialog was found;
installing `zenity` brings them all.

the media keys work on linux too: kessler registers on the session bus as an
mpris player (`org.mpris.MediaPlayer2.kessler`), which is where kde, gnome and
most other desktops send play, pause, next and previous. the same registration
puts what is playing, with its cover, into the panel's media controls. seeking
from the panel is not offered. on a machine without a session bus (a pi
started from the console) there are no media keys, and nothing else changes.

### the title bar on linux

where the desktop draws the window's title bar itself — kde, xfce,
cinnamon, every x11 desktop — kessler wears the desktop's own. gnome on
wayland draws none for it, and kessler then draws one in gnome's own look
(adwaita): light or dark with the desktop, its buttons on the side gnome is
set to put them (`org.gnome.desktop.wm.preferences button-layout`).

**menü → darstellung → leiste oben → einstellungen → fensterleiste** (`[ui] window_bar`, linux
only): `system` (the default), the bar as above; `kreise`, no bar but
kessler's own three buttons in a top corner; or `ohne`, none at all, buttons
included — for a tiling window manager, where they only take room. **knöpfe
stehen** (`[ui] window_circles_at`) puts the circles on the right (`rechts`,
the default), beside the menu — minimize, maximize, close —, or on the left
(`links`), where a mac has them and in its order: close, minimize, maximize.
`alt` and a click on maximize makes the window full screen (unless the desktop
keeps `alt` and a click for itself), where the circles are not shown.
**fensterknöpfe** under it (`[ui] window_buttons`) gives them one color of the
scheme (`einfarbig`) or three (`drei farben`). without the bar the empty parts
of the band at the top move the window and a double click there makes it as
big as the screen and back, and the window grows from its edges and corners.

### the system's accent color

`macos`, `gnome` and `ubuntu` take the accent color the system is set
to, with no setting of their own: chosen in the system, it is there — on a mac the one under system settings → appearance (looked at again
every few seconds; on `mehrfarbig` the scheme keeps its own blue), on linux
gnome's, ubuntu's or kde's, as the desktop portal says them — for what
plays, in its hue, as dark on the light ground or as light on the dark one
as words need it. the heads lose their own color where it is the accent's
hue. where the system says none, and in every other scheme, the scheme's
own accent stays.

### emacs

`extras/kessler.el` works kessler from emacs, on linux, through the same
command line (`kessler toggle`, `next`, `prev`, `stop`, `now`):

```elisp
(load "/path/to/kessler/extras/kessler.el")
(kessler-keys-mode 1)        ; c-c k space, n, p, s, i
(kessler-mode-line-mode 1)   ; what plays, in the mode line
```

`kessler-program` names the program where it is not on the path,
`kessler-mode-line-every` how often the mode line asks (five seconds). the
commands are there without the modes too: `kessler-toggle`, `kessler-next`,
`kessler-previous`, `kessler-stop`, `kessler-now`.

### a tiling window manager, and other desktops

sway, i3, hyprland and the like:

- **window rules** match `kessler`, the window's wayland app id and x11
  class — in sway `for_window [app_id="kessler"] move to workspace 9`, in
  i3 `for_window [class="kessler"] …`. a narrow tile is fine: below 640
  points the window goes over to its narrow layout, whose columns slide, and
  it works down to 360.
- **keys.** the window's own keys work as anywhere. for keys that reach it
  from another workspace, bind the command line, which talks to the running
  window over the same session bus as the media keys:
  ```
  bindsym XF86AudioPlay exec kessler toggle
  bindsym XF86AudioNext exec kessler next
  bindsym XF86AudioPrev exec kessler prev
  ```
  `kessler play`, `pause` and `stop` are there too; `playerctl` does the
  same, if it is installed. `kessler now` prints what plays —
  `autechre — foil`, `(angehalten)` after it while paused, nothing while
  stopped — for a status bar: in waybar a `custom` module with
  `"exec": "kessler now", "interval": 5`.
- **the symbol in the panel** is a statusnotifieritem, as kde and waybar's
  `tray` show it; i3bar shows only the older xembed kind, and does not show
  it.
- **a notification for each new track** — menu → allgemein → wiedergabe →
  `benachrichtigung` (`[ui] notify`, off at first): title, artist and record
  and the cover, by way of whatever shows notifications (mako, dunst, the
  desktop's own), while the window is not in front — it is often on another
  workspace. each takes the place of the one before rather than stacking.
- **the ipod is mounted by kessler** where nothing else does: without a
  file manager that mounts what is plugged in, an ipod stayed a disk nobody
  opened, and kessler never saw it. now kessler finds one by its name under
  `/dev/disk/by-id` (`usb-Apple_iPod…`) and asks udisks to mount it
  (`udisksctl mount`, as the person sitting there, no password); the status
  line and the log say where it went, or why not. menu → ipod → `ipod selbst
  einhängen` (`ipod_mount`, on at first) turns it off. it needs `udisks2`,
  which nearly every distribution has.
- **ejecting** unmounts by way of udisks too and then powers the ipod off,
  so it says it may be unplugged, as after a mac ejects it. without udisks,
  `umount` as before.
- **light and dark** follow the desktop by way of the desktop portal
  (`org.freedesktop.appearance` `color-scheme`), which gnome, kde and the
  portals of sway and hyprland answer alike; gnome's `gsettings`, which nothing
  else answers, is asked only where there is no portal.
- **dragging files in** from a file manager works under x11 and not under
  wayland, where the toolkit cannot take a drop yet. menu → musik →
  `ordner…` brings a folder in instead.

## connecting an old ipod

the 3rd generation (2003) syncs over both firewire and usb 2.0 but charges only
over firewire. on a modern mac that means a thunderbolt → firewire 800 adapter
plus an 800 → 400 cable, or the ipod's own power supply. if the battery is flat
the device will not mount at all over usb alone.

## not done yet

- album artwork on the ipod (ithmb conversion)
- lists as `.m3u` files beside the music, and on the ipod
- the ipod's own playlists in the window — they are read and counted, not shown
- watching the music folders while the window is open (today they are read
  again when it opens, and on „jetzt neu einlesen")
- listenbrainz (last.fm scrobbling is done)
