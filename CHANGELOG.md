# changes

what changed from one version to the next, newest first. a test checks that
the topmost version is the one being built.

a line starting with `## ` is a version; one starting with `- ` is a change.
everything else is skipped.

## 1.5.645

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.645.png" width="280" alt="a drawing by felix h-w: a large round shape with an uneven edge, like a rock, held by three tall frames of thin bars that stand around it, their rungs bending around it"></p>

<p align="center">new new new</p>

wish you all a happy new year. i added the ability to separate the navigation. this is mostly for people who like to have all the controls visible, but i also added one where the controls sit outside of the column itself. i'm also working on decluttering the menu and refining the structure overall. if someone has ideas, let me know.

- **navigation**: under appearance, "navigation layout" has three small pictures to choose from. "above the artists" is how it was. "above the heading" puts the rows over the column's heading: they scroll away, and the heading stays at the top. "as its own column" (beta) puts them at the far left of a wide window, and lists, the queue and the side columns open from there too. if you had "filters in a column of their own" on, it stays on
- **navigation items**: that is what the menu now calls the filters. "all" is called "all albums". as a column of their own, albums, artists, compilations and genres say how many there are. "genres" opens in the place of the albums, which come beside it once you choose one
- **show on opening**: the music can open on any row you have switched on, compilations or genres too
- **radio**: a click on a station now opens its page, with "play", "keep" and its program where there is one. to play it right away, double-click it or press enter. "other artists" is about your own library, so it no longer stands beside the radio
- **podcasts**: in the lists, a thin line under an episode's picture shows how far you heard it (podcasts → "progress" turns it off). on the episode's page, "resume" says where it goes on, "download" how large the file is, and wide pictures are as tall as square ones
- **search**: forgives a typo, and signs no longer matter: "acdc" finds ac/dc, "dont" finds don't
- **artists**: says what someone does ("pianist, singer, born 1990 in danzig"), and picture and text are mostly there within seconds. texts no longer go missing when a service is busy
- **next**: while the queue is closed, what plays next stays at the bottom right, and draws in to the title after 20 seconds. from the radio or the podcasts, a click on it goes to the queue
- **letter bar**: no longer beta. on in a new installation, and as you left it if you already have kessler
- **columns**: one that opens or closes because you chose something in a list now slides too, as "info" does. one that only changes what it shows does so at once
- **sync**: you only choose the place, kessler finds or makes the folder there, and the menu says in a few points what is synced. two devices now agree on a podcast's name
- **ipod**: "report" and "tidy up" are in the menu too, for linux desktops that keep alt + click for themselves. the report is always in english
- **log**: also says what the sync did, when an ipod came and went, and what failed. something that is offline is mentioned once, not at every try
- **network**: kessler asks musicbrainz, apple, last.fm and lrclib more slowly, waits when they are busy and says why. a feed or a station out on the internet can no longer make it fetch something from your home network
- **fixed**: "typeface" and "weights" show your choice at once, not one click later. "reset" in the settings shows at once too. podcast names show a plain "&" again
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.582

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.582.png" width="280" alt="a drawing by felix h-w: a tall frame of four round bars, its foot held in a block, a cloth tied between its corners, a fist pushing into it from the side so that it bulges"></p>

<p align="center">new new new</p>

- **filters**: the rows over the names can each be switched on or off, as on the iphone (unreleased). new in the music: "last heard", "not heard for long" and "genres", which open in a column beside the artists. new in the radio: "last heard", "countries", "genres", "kept songs" and "discover", for browsing stations by country and genre
- **filters in a column of their own (beta)**: for wide windows, the filters stand at the far left, under appearance → motion. off until you switch it on
- **timeline**: two new ways to show a podcast's chapters, "circles" and "arrow", as on the iphone (unreleased). click a number to go to its chapter. "strokes" stays the default, and all three name the chapter you point at
- **settings**: the choices stand side by side, one click each, and colors, pictures, search field, typeface, top bar, icon and screen saver have pages of their own with a preview
- **top bar**: beside the words, the arrows, repeat and shuffle are smaller again, as fine as the words themselves. "top bar" has a section of its own under appearance
- **side columns**: "switch" at the top of a column (or `shift` + `w`) shows what else can stand there. closing one closes it for good, instead of bringing back the one before
- **keyboard**: it now goes into the side columns and an episode's page too — log, lyrics, info, equalizer, ipod. `shift` + `tab` goes back, `shift` + `p` jumps to what is playing, `shift` + `s` sorts the column
- **podcasts**: a right-click menu in the queue, for several episodes at once too
- **emoji**: titles, chapters, names and notes show them in the color of the text, instead of empty boxes
- **linux**: "title bar" has a new choice, "circles": no title bar, but kessler's own buttons to minimize, maximize and close, on the right or the left (#20)
- **icon**: choose between "letter", "drawing 1" and "name", as on the iphone (unreleased)
- **narrow window**: a column you open slides into view, and closing it takes you back to where you were
- **fixed**: columns open and close as they should in every order, a new list no longer hides a running ipod transfer, and right-click menus are as wide as their longest entry
- **kessler saga**: now and then a small figure walks through the picture
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.548

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.548.png" width="280" alt="a drawing by felix h-w: three animals in a row on a big block, the last one reared up with a paw against a tall pillar beside it, a small sun above them"></p>

<p align="center">new new new</p>

- **data**: a new tab in the settings shows what kessler keeps on this computer, counted and weighed. "kept songs" and what it knows about artists open as sheets you can search by just typing
- **listening history**: what you heard, day by day, searchable. only on this computer, not in the sync, never reported anywhere — and off until you switch on "record"
- **radio**: the show on now has its picture, the time left, its text and its links right in the schedule, and kept songs have a column of their own. station pictures are sharper
- **podcasts**: an episode's page says its number, day, length and what is left, and whether it is kept, downloaded or queued. the time line shows how much has loaded. skipping by 45 seconds is gone; if you had it, it is 30 now
- **track list**: "long titles" can run over several lines, and tracks without a number can show a stand-in one — only on screen, never written to the file
- **small heads**: letters, days and albums stay at the top while you scroll, until the next one pushes them away. "scroll along" brings back the old way
- **muto**: a new cut of the typeface, with its own signs for the player's keys. choose its weights, one or two of them, or "automatic", which follows light and dark. your choice carries over
- **keys**: new "triangles" (◀◀ ▶▶), and an order "like ios", after the iphone app (unreleased): repeat, back, play, next, shuffle. all signs in the header are one size
- **settings**: sorted anew, with clear sections, and "reset" at the very end of general
- **sync**: a paused episode moves to where you left it on the iphone (unreleased) instead of overwriting it, and changes made while a sync runs are no longer lost. on request, the iphone gets texts and pictures about your artists too
- **sync, safer**: kessler no longer follows links left in the sync folder
- **english**: american spelling throughout
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.503

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.503.png" width="280" alt="a drawing by felix h-w: two tall blocks, each split down its length, a rod running from one to the other — in the left one a crank in the slit, from the right one its end sticking out at the back"></p>

<p align="center">new new new</p>

- **artists**: an album with guests or many singers ("feat." on one track, a soundtrack) keeps its running order — in the list, when playing an artist and on the ipod. thanks to @nussbi0 for this fix ♥
- **letter bar (beta)**: the letters come and go one by one, each at its own pace, and go out and back in when the order flips between a–z and z–a
- **pictures**: two new screens — "tinted", the picture in the scheme's one colour without any dots, and "zhou-fang", a more even dither
- **keys**: under "header", the keys at the top as "words" or "signs" (▶, pause, ◀◀ ▶▶), as on the iphone (unreleased)
- **podcasts**: the queue reads like the music's — the episode on the left, the podcast on the right, "2 to go" above
- **figures**: the zero in the mono figures has no slash, chapter start times are in the mono figures too, and times in the log and the sync say "9:02", not "09:02"
- **colour schemes**: some are named after what they show rather than after other brands — "altes lcd", "hu karte", "fx", "towns", "pc 98", "68000", "カレー屋", "adwaita", "yaru". your choice carries over
- **settings**: clearer names, as on the iphone (unreleased), and "pictures" right under the colours
- **build**: builds with the newest rust again
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.486

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.486.png" width="280" alt="a drawing by felix h-w: a big funnel full of tangled thread on a table, a jointed arm reaching from it down to a round drum, and beside it a wheel with a crank, a single thread running from the crank to the floor"></p>

<p align="center">new new new</p>

- **opus (beta)**: kessler now plays and reads `.opus` files, and opus inside `.ogg`. marked beta because it has seen little real music yet — tell us if one sounds wrong
- **new colour scheme**: "kleines rotes schülerbuch", named after *das kleine rote schülerbuch* ("the little red schoolbook", 1969), a handbook that encouraged pupils to question school — its german edition is written all in lower case, as kessler is. cream like its pages, words in a black just short of black, and every picture in the red of its cover. dark, the same in cream on black
- **colours**: beside each scheme in the menu, three small dots in its colours, so you can tell it before you try it
- **icon**: the k stands at the same size in its tile everywhere — on gnome, kde and the other linux desktops it was a little too large. new logo animation in this readme
- **to the iphone over wi-fi (beta)**: the connection to the iphone app (unreleased) is encrypted, and an iphone can be paired once by comparing a number — no sync folder needed
- **sync, safer**: a sync file can no longer make kessler fetch pictures or pages from devices in your home network, very large or overfull files are refused, and nothing is written through links someone left in the folder
- **links**: a click on a link in podcast notes, artist info or a station page only ever opens a web page or a new mail — never a file or another program on your computer
- **podcasts**: an episode marked "heard" is archived too, and "not heard" brings it back, as on the iphone (unreleased). on an episode's page, "sleep" and "download" share a line. "checking for new episodes" at start shows only when you start on the podcasts
- **library**: renaming files no longer leaves doubles, files kept in icloud only stay in the library and are fetched when played, hidden files are skipped, and a missing file can be taken out with "remove from library"
- **footer**: bottom right says what plays "next", fading in and out softly; last.fm speaks only briefly
- **settings**: "to the iphone" (app unreleased) moved under music, and the explanations in the menu are simpler — first what a thing does, then only what you need
- **lighter**: right-click menus and marked rows cost less work, so kessler idles more quietly
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.456

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.456.png" width="280" alt="a drawing by felix h-w: a thick tube on a block, cut open at a slant at the top, a small mechanism with a nut inside, long strokes coming down at it from the left"></p>

<p align="center">new new new</p>

- **sync**: kessler keeps the stations, the podcasts you follow, where you are in each episode and the songs you kept in step with kessler on the iphone (unreleased), through a file `kessler-sync.json` in a folder of your choice (icloud drive, syncthing …). no account, nothing goes anywhere else. off until you switch it on
- **to the iphone**: right-click a track, an album or an artist → "to the iphone". the files go through the sync folder, or straight over the home network ("wi-fi (beta)") while kessler on the iphone (unreleased) is open. a track goes only once, unless its tags change. off until you switch it on
- **podcasts**: "all" is now called "newest", and opening the podcasts no longer marks it before you click or press a key
- **radio**: in your own order the heading just says "stations"; a click sorts a–z, then z–a
- **icon**: drawn like the one on the iphone (unreleased), with a finer k, and as large as the other apps in the dock. with dark icons, only the k is in the accent on a dark ground as dark as apple's
- **marking**: marked rows are quieter, and the mark in the artists goes when you click elsewhere
- **linux**: without a folder dialog (no zenity or kdialog), the folder is typed in the menu, with tab to complete
- **mac disk image**: the notarized `.dmg` has its picture again — the finder is given time to see the new image and up to three tries to set the window up. `KESSLER_REQUIRE_DMG_BACKGROUND=1` makes `notarize.sh` stop rather than ship one without it
- **screen saver**: "release note drawings" has this new drawing too

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.429

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.429.png" width="280" alt="a drawing by felix h-w: tall slabs standing in pairs, a wooden beater lying on each, and mallets on long handles swinging at them, like a xylophone of posts"></p>

<p align="center">new new new</p>

- **index**: names stand under their first letter, as a small heading, in the artists, the podcasts and the stations while they are sorted a–z
- **letter bar (beta)**: under music → artists, a column of letters slides in at the right of the artists when the pointer is there. a click jumps to the letter, an arrow shows where you are
- **radio**: a click on "stations" sorts them a–z, z–a or back to your own order "by hand". dragging works in your own order, which is kept
- **settings**: a new tab "music" holds what is the music's alone, like "radio" and "podcasts" hold theirs. "side columns" holds info, lyrics, log and other artists. last.fm moved to "general", as the radio scrobbles too
- **info**: "facts" is now called "key facts"
- **footer**: without "bottom margin", a column no longer jumps up and down when a message appears in the corner. the message gets a soft background instead
- **timeline and volume**: the handle is slimmer and comes out a little after the line
- **smoother**: what kessler finds about an artist is saved in the background, so the window no longer halts for a moment while the radio plays
- **screen saver**: "release note drawings" has this new drawing too
- **for anyone who wants to help**: a new CONTRIBUTING.md says how to build, test and debug kessler. the code now keeps its explaining comments. `KESSLER_LOG` filters the log
- **mac signing**: `notarize.sh` no longer stops when the upload fails, and `KESSLER_UPLOAD=0` turns the upload off

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.411

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.411.png" width="280" alt="a drawing by felix h-w: a folding lattice of flat slats with rows of holes, joined by round pins, standing open like a scissor gate"></p>

<p align="center">new new new</p>

- **screen saver**: new "release note drawings" shows the drawings from the release notes, one after another, with the release in the corner
- **window buttons (mac)**: under appearance → header, the three buttons can be simple circles in the colours of your scheme ("one color", the default, or "three colors"), or the mac's own. the columns now line up with them
- **system colours**: "macos", "gnome" and the new "ubuntu" scheme take the accent colour you picked in your system settings
- **linux**: on gnome with wayland the title bar now looks like gnome's, buttons on the side gnome puts them. "title bar: none" hides it, for tiling window managers
- **system font**: can be chosen under typeface. muto stays the default
- **emacs**: keyboard → "emacs" adds emacs keys (ctrl + n p f b, ctrl + s, ctrl + g …). `extras/kessler.el` controls kessler from emacs on linux
- **footer**: "bottom margin" on or off, always the same height. "library counts" and a new "clock" sit in it
- **header**: in a narrow window the title gets the room, and "super compact" turns into "compact" so the time line fits
- **radio**: rename stations and give them your own picture (right-click). stations find their logo on their own website, and songs get a cover under "info"
- **podcasts**: episodes look like albums now, with the date and how much you heard. a click on the podcast's name opens it
- **look**: an optional thin "outline" around pictures. "fade between views". key `0` makes all columns equal again
- **colours**: "wilder mann" plays in aqua, "zeitvogel" in lavender, on a calmer green by day
- **smoother**: no more stutter when scrolling "recent", switching light and dark, or after minimizing. less bounce when scrolling with a trackpad
- **safer**: kessler only talks http and https, keeps to https for covers, and your settings file is readable by you alone
- **info**: picks the right artist when several share a name

thank you to everyone who tried kessler, wrote, sent ideas, found bugs and helped test. ♥

## 1.5.354

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/release-1.5.354.png" width="280" alt="a drawing by felix h-w: a box standing on its edge; from a lever in a slot on its side a string runs to a small weight on the floor; through a window in its front a dog-like animal looks up at a wheel, and beside it a tall slot is filled with round beads"></p>

<p align="center">new new new</p>

- **ipod classic, nano 3g and 4g (beta)**: kessler can sync them now. it signs their database with the device's own key. "(beta)" stands next to the model, so tell us how it goes
- **ipod detection**: models are recognised the way libgpod does it, by model number, serial number and usb id (behind a hub too). an ipod without its `SysInfo` (a memory card instead of the disk, say) is recognised, or you pick the model by hand under "choose model…"
- **ipod sync**: choose what flac & co. become (aac 256/320/192, alac or mp3 320; on linux ffmpeg does aac and alac too). a running sync can be stopped. "tidy up" (⌥) clears files the ipod's database does not list, and "convert again" converts tracks again that sit on the ipod in another format. names go over in composed unicode, so old ipods show "ü" and not a box
- **ipod column**: the 3rd generation turns as itself, with its four buttons
- **linux sound**: plays through pulseaudio or pipewire to the output the system has chosen (bluetooth headphones too) and follows it when it changes
- **info**: the facts read as a sentence ("born 1962 in jacksonville."), members still in a band say "now", the person or band comes first and your library after. the band's own website is first under "read more", the picture's source is a link, and "refresh" says when it last looked
- **look**: every row has the same, slightly rounder plate. words that appear under the pointer sit in its middle. only one long title scrolls per column, and the queue shows the artist on every row
- **"remove"** asks "really?" before it removes
- **network**: when a service is overloaded (musicbrainz sometimes is) kessler asks again, and says so in plain words if it still fails
- **fixed**: the touch bar picture shows again

## 1.5.322

<p align="center"><img src="https://raw.githubusercontent.com/radiorauschen/kessler/main/docs/screenshots/version-1.5.png" width="280" alt="a drawing by felix h-w: a figure in a hooded coat sits on a ladder-back chair at a table, a hammer in one hand, pointing at a small stool standing on the table; on the floor a dog sleeps curled round a log"></p>

<p align="center">new new new</p>

- **touch bar**: on a macbook with a touch bar kessler shows what is playing while its window is in front — cover, title · artist, back, play/pause and next — and between title and keys the search field's picture (kessler saga, vectorscope, snake, life, sphere, mandelbrot, zarathustra or "needles"), reaching as far as the keys; "whole bar" lets the picture fill the bar beside the cover, a tap on it plays or pauses. switched on under appearance → menu bar → touch bar
- **mac, headphones**: taking the headphones off — airpods out, bluetooth off, cable pulled — pauses kessler instead of playing on through the speakers, on apple silicon's own headphone jack too; can be switched off under playback → pause without headphones
- **search field, "needles"**: a new picture — two needle meters like an old tuner's behind the field as a window, "level" (on the radio "signal", how much of the stream is in store) and "balance", where the sound stands between left and right; the needles swing with mass and damping, pixelled and screened like the other pictures, with a rate of their own (24, 12, 8 or 4 steps/s)
- **kessler saga**, very rarely: the picture zooms out and the figure walks past huge postmodern buildings; little dog-like creatures, each built differently, come along; night with stars and a crescent moon, rain, snow; now and then a long stillness in almost empty land
- **podcasts, episode page**: an episode picture that is not square stands in its own format at the column's width, and a wider picture the feed offers beside the square one (as npr's) is taken; time stamps in an episode's notes can be clicked and jump there, links open in the browser; html entities ("&nbsp;", "&hellip;" …) are read; "listen", "file" and "list" no longer jump about, and stand two over one where three do not fit; the same page under "downloaded" and "kept"
- **podcasts**: a new episode carries a small "new" in the corner of its picture; a podcast's page says who stands behind it before "weekly" when that is someone else than its makers ("new york times opinion", "npr"); closing "info" closes the column; a broken-off download goes on where it stopped next time, where the server allows, and half downloads older than a week are cleared; menu → podcasts "folder · show in finder"; an episode kept on disk plays from disk even when the feed moves its file
- **podcasts, faster**: feeds whose server cannot say whether anything changed are skipped when they are the same as last time; pictures come small from more servers; the episode list draws only what is in sight and no longer copies the episodes every frame
- **info**: "picture shape" — "square", or "original": the picture in its own shape, the uncropped wikipedia picture for an artist, a station's as it came, never taller than 0.8 of the column's width; at the very bottom "sources", where picture, text and facts came from, with author and licence for a wikimedia picture
- **smoother**: covers go to the graphics card at most four a frame; large pictures and an artist's picture are read and screened in the background; the letters of every type role are laid into the font atlas at the start instead of while scrolling; album heads no longer measure every record's facts again after a view change; on the mac a frame waits behind at most one other for the screen, so hover and scrolling arrive a frame sooner
- **volume**: scrolling with the pointer on the volume rule turns it, its figure showing for a moment
- **look**: the lines beside a cover and beside a station's picture stand in its middle as the eye sees it, from the first line's x-height to the last line's baseline; the plates of a clicked and a hovered row a little softer and stronger, fading briefly instead of jumping; the fades at the top and bottom of lists lower and growing in softly; timeline, volume knobs and scrollbars with slightly broken corners; record heads switching between text beside and under the cover fade and glide instead of jumping
- **super compact**: with only one view on, the room of its word closes once the word has faded, and the rest of the line moves over
- **text fields**: `option` + `backspace` deletes the word before the cursor, `option` + `delete` the word after it — in the search field, a playlist's name, the tag editor and an artist's note; `cmd` + `backspace` in the search field deletes everything before the cursor
- **new version**: menu → general → "check at start" (off at first) asks github at every start and says at the bottom right when a newer kessler is there
- **ipod**: the database's header keeps its language and library id as itunes writes them, and kessler fills them in where they are missing
- **fixed**: coming back from the radio to the music left "recent" lit up again; pictures screened in the background sometimes stayed empty until the mouse moved; the signal needle could show the old station's value for a moment; the words under the meters now change with the language

## 1.5.273

- **colours as a system**, the same in every view and every scheme: heads (column heads and the heads inside a column — „aus wikipedia", „mitglieder", „kapitel", „heute", the menu's) in a colour of their own; reading text — wikipedia, a station's, a podcast's and an episode's description — in the names' ink; small facts (years, dates, counts, bitrate) in the third tone; what can be clicked in the second tone; the accent only for what plays
- **head colours**: every scheme now names its own, clearly apart from the facts, the second tone and the accent — 27 schemes had none and set their heads like the facts; they take a colour from where they come from (solarized's violet, nord's aurora, adwaita's purple, dracula, gruvbox …); runebending's heads in lilac; hudson's and coco壱番屋's no longer look like the accent; a test keeps every scheme that way
- **chosen** is in the ink and bold in every list — a played row of the queue and a chosen view too, in music, radio and podcasts; the views over the podcasts („alle", „offen", „heruntergeladen", „gemerkt") are set like „alle", „zuletzt", „kompilationen" over the artists, and a podcast has the arrow and the accent only while its episode plays
- **episode page**: what can be done to it in three groups under small heads — „hören", „datei", „liste" — side by side where the column is wide enough, else one under another; „datei löschen" also while it plays, and „herunterladen abbrechen" for a download under way or waiting (also in the right-click menu)
- **title, name and facts** set alike everywhere: an episode's page and a podcast's head set their title, podcast or makers and facts as a record's head does — the same cuts, tones and steps
- **members**: a former member in the same colour as the current ones, with „(ehemalig)" after the years; the second tone stays for names in your library that can be clicked
- **english**: an episode's „merken" is „bookmark" now, not „keep"

## 1.5.266

- **podcasts, search**: the search field now also searches the podcasts you follow and their episodes, at once as you type — by name, author, title and description; the first column shows „in deinen podcasts" (the podcasts something was found in, each with how many episodes match, and „folgen" to list all matching episodes) and, below it, „neue podcasts" from the directory; the episodes column narrows to what matches and counts it
- **podcasts, download**: episodes can be downloaded without playing them — „herunterladen" on the episode's page, in its right-click menu, or for several marked at once; they download one after the other in the background („lädt herunter 34 %") and then stand under „heruntergeladen" (formerly „geladen")
- **podcasts, kept**: an episode downloaded by hand stays after it has been heard and is not cleared by „heruntergeladene löschen nach"; only deleting it, or archiving it with „archivierte dateien löschen" on, lets it go
- **podcasts, keyboard**: a podcast in the first column has a menu of its own — right click, or `v` on the one chosen — with „folgen" / „nicht mehr folgen", so a podcast found can be followed without the mouse
- **record heads**: when the details do not fit beside the cover they wrap onto a third line; a new option „unter dem namen" (menu → ansicht) brings back the old single line; first start with 80 pt covers
- **last.fm** at the bottom right says what the time means („last.fm zählt in 2:10", then „gezählt") and hides while paused; on the radio a pause no longer counts as listening
- **small type** with a little more line spacing: episode and podcast descriptions, station details, notes in the menu
- **small things**: in the radio the columns reach down into the foot as in the music; „beim öffnen zeigen" indented under the row it belongs to; the bottom right no longer shows the music search's counts while searching podcasts
- **fixed**: on the mac at a zoom below 100 % the search field in „super kompakt" slid onto the window buttons; in the combined view `gg` (or `k` onto a record's first track) left the cover half hidden

## 1.5.248

- **radio** steadier: a station is heard once two seconds of it have come in, and up to eight seconds are kept ahead; should the network still run dry, it waits for two seconds again — one pause rather than a stutter
- **record heads** in the combined view: album, artist and the facts (number of tracks, year, genre, added, bitrate) on three lines beside the cover, or two beside a small one; from 140 pt the lines stand under the cover
- **track list**: a new column „bitrate" (sortable, off at first); with more than one album in the list, each gets a small heading of its own
- **podcasts and radio**: the same line spacing as the music; the facts of an episode and of a station in the colour of „flac"; the picture of an episode a little larger
- **cover size** slider in proportions rather than points, so the small sizes get more room; first start with 85 pt and the bitrate shown
- **app icon**: the rounder corners of current macos, a glassy edge, a lighter shadow, the k in its optical centre; schemes with a grey ground take a stronger colour of their own, so that icons are easier to tell apart
- **small things**: reading the library at start shows quietly at the bottom right, and messages there fade more slowly; in the narrow window the columns reach further down
- **measuring**: the radio writes when it connects, reconnects or breaks off, when its store ran dry and when the sound comes in slower than the station's bitrate; the brackets name only what wanted the next frame soon

## 1.5.223

- **new version**: on the mac it opens the newest signed and notarised dmg directly instead of the release page
- **mac download**: one fixed link that always points to the newest notarised dmg (see the readme)

## 1.5.222

- **podcasts, queue** as in the music: played episodes stay above it, faint, a double click jumps back or ahead, a cursor of its own for the keyboard (j/k, d, shift + j/k, shift + d twice empties it, shift + arrow marks several), every episode only once; an episode still loading keeps its place and says „lädt…"
- **ipod, experiment**: downloaded episodes not yet heard as a playlist „podcasts" on older ipods; heard ones leave again at the next sync
- **ipod sync** sturdier: the database is written in full before it replaces the old one; a missing folder fails only that track
- **radio**: the line stays calm while connecting („sender verbinde…" with running dots), changes cross-fade, dot and „live" glide; with muto the animation starts as a square that rounds into a circle at the end
- **menu bar (mac)**: sleep timer in the menu while an episode plays (also in the linux panel); cover above the title with an even margin all round
- **smoother**: no short stutter every 15 seconds during an episode any more; fewer redraws while an episode streams; loudness levelling measures several records at once
- **small things**: a large soft shadow under the context menu; „bei last.fm lieben" in the context menu; system cursor on the column divider; number of artists at the top right (menu → künstler:innen); arrows no longer run on when switching back; the rest of a mouse-wheel step no longer spills into the next column; „windpark soft" under „über" is a link
- **fixed**: very large podcast feeds would not load; changing episodes briefly showed the music title at the top
- **measuring**: shows the memory now and what the podcasts do (feeds, views, loading)

## 1.5.200

- **equalizer** (`z`): a column of its own in music, radio and podcasts — ten bands, presets, two of your own; lowers itself automatically so that nothing clips
- **views**: music, radio, podcasts and ipod can each be switched on and off (menu → allgemein, or `c` and a digit); on the first start everything is off and the window says how to switch on; every view remembers its own side column
- **keyboard**: radio and podcasts entirely by arrow keys, the context menu with `v`, the cursor in the search field with ← →, key overview (`?`) rearranged
- **podcasts**: feeds are only asked whether anything changed; series by season and episode; sleep timer in the footer; much less memory
- **radio**: starts without a station; a station without a connection no longer holds up the window and is tuned in again
- **playback**: after a pause or a lost output device it goes on at the same place; a crashed decoder no longer takes anything down with it
- **pictures**: a sample picture under darstellung → bilder that shows grid, tones and fineness at once; pictures in the search field reach the edge; kessler saga with an opening and more landscape
- **mac**: draws directly through metal (less memory), a square symbol in the menu bar, a new icon with edge and shadow, a .dmg with its own picture, signing and notarising by script
- **linux**: mouse wheel and title bar as on the mac, vulkan if wanted (`KESSLER_GRAFIK=wgpu`)
- **menu**: „tasten", „neue version" and „sparsam" under allgemein; rating as stars; the system clipboard; a new default colour scheme 公園, light or dark as the system is
- kessler collects nothing: no telemetry, no analytics, no crash reports — now also stated in the readme and the manual

## 1.5.116

- **podcasts**: episodes by feed address or search, new episodes in the background, downloading, listening on where you left off, keeping, archiving and deleting per episode, chapters on the timeline, a queue of its own (`w`), the show's description and links (`i`), „offen" for what has not been heard, sharing, a sleep timer to the end of the episode
- **radio**: stations by stream address, search by genre, country and bitrate, what plays next where the station says, calmer empty states
- **menu** rearranged: tabs of their own for allgemein, radio and podcasts; radio, podcasts and ipod can be switched off entirely; „einstellungen zurücksetzen"
- **masthead**: new switches between music, radio, podcasts and ipod, the menu button in several shapes, every control by one colour rule
- **pictures**: a new grid „blue noise", newly chosen grid colours; smaller pictures and a bounded picture store, much less memory
- **search field and screen saver**: kessler saga, ball, zarathustra in misaki as running text, a lyrics saver with the sung line in the middle
- **playback**: rodio 0.23 — no more clicks between tracks of different sample rates, no distorted voices when changing between music, radio and podcast, seeking without hanging
- **other artists** as a tree, left-aligned, brackets in the colour of their names
- menu bar (mac) with the cover of the playing episode; junicode and chivo mono are out again; many smaller fixes

## 1.4.134

- the first public version of kessler: a music player with ipod management for the mac and linux, with radio, last.fm, lyrics, information about artists and three languages
