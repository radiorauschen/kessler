# abgleich: sender, podcasts und lieder zwischen mac, linux und iphone

Ohne Konto und ohne Server: kessler schreibt eine Datei `kessler-sync.json` in
einen Ordner, den man selbst wählt und der sich anderweitig abgleicht — iCloud
Drive, Syncthing, Nextcloud, Dropbox. Jede kessler-Ausgabe liest die Datei,
führt sie mit dem eigenen Stand zusammen und schreibt das Ergebnis zurück.

Abgeglichen werden die **gemerkten Sender** (mit ihrer Reihenfolge von Hand),
die **gefolgten Podcasts**, der **Hörstand der Folgen** (wo eine Folge
stehen geblieben ist, ob sie gehört ist) und die **gemerkten Lieder** aus dem
Radio.

## Wo

- mac/linux: `sync_folder` in den Einstellungen (menü → allgemein → abgleich),
  z. B. `~/Library/Mobile Documents/com~apple~CloudDocs/kessler`.
- iphone: menü → kessler → abgleich → ordner wählen (über die Dateien-App,
  derselbe Ordner in iCloud Drive). Die App merkt ihn sich als Lesezeichen.

## Die Datei

```json
{
  "format": 1,
  "written": 1764230000,
  "by": "iphone",
  "stations": {
    "order": 1764229000,
    "kept": [
      {
        "url": "https://icecast.radiofrance.fr/fip-hifi.aac",
        "name": "fip",
        "changed": 1764228000,
        "favicon": "https://…/fip.png",
        "homepage": "https://www.radiofrance.fr/fip",
        "country": "France",
        "countrycode": "FR",
        "language": "french",
        "tags": "eclectic,jazz",
        "codec": "AAC",
        "bitrate": 192
      }
    ],
    "gone": [
      { "url": "https://…", "changed": 1764100000 }
    ]
  },
  "podcasts": {
    "followed": [
      {
        "feed": "https://…/feed.xml",
        "title": "…",
        "changed": 1764228000,
        "author": "…",
        "artwork": "https://…"
      }
    ],
    "gone": [
      { "feed": "https://…", "changed": 1764100000 }
    ]
  },
  "episodes": [
    { "audio": "https://…/folge-12.mp3", "place": 1312, "heard": false, "changed": 1764228500 },
    { "audio": "https://…/folge-11.mp3", "place": 0, "heard": true, "changed": 1764100000 }
  ],
  "songs": {
    "kept": [
      {
        "artist": "nina simone",
        "title": "sinnerman",
        "changed": 1764228600,
        "station": "fip",
        "at": "2026-11-27 22:27"
      }
    ],
    "gone": [
      { "artist": "…", "title": "…", "changed": 1764100000 }
    ]
  },
  "iphone": {
    "changed": 1764228700,
    "has": {
      "3f2a9c01d4e5b6a7": "8123456-1764000000"
    }
  }
}
```

- Zeiten in **Sekunden seit 1970** (UTC), ganze Zahlen.
- `format` ist 1. Eine größere Zahl, die man nicht kennt: nichts lesen, nichts
  schreiben, im Menü „neuere version nötig“ sagen.
- `by`: `"mac"`, `"linux"` oder `"iphone"` — nur zum Anzeigen.
- Ein Sender ist durch `url` bestimmt, ein Podcast durch `feed`.
- Pflicht sind `url`/`name`/`changed` bzw. `feed`/`title`/`changed`; alles andere
  darf fehlen. Unbekannte Felder werden überlesen.
- `bitrate` ist eine Zahl (kbit/s), 0 oder fehlend heißt unbekannt.
- `stations.kept` steht **in der Reihenfolge von hand**; `stations.order` ist,
  wann diese Reihenfolge zuletzt geändert wurde.
- Eine Folge ist durch `audio` bestimmt, die Adresse ihres Tons im Feed
  (`enclosure url`). `place` ist die Stelle in ganzen Sekunden, 0 heisst von
  vorn; `heard` heisst gehört. `episodes` darf fehlen (ältere Ausgaben).
- Ein gemerktes Lied (aus dem Radio) ist durch `artist` und `title` zusammen
  bestimmt. `station` ist, wo es lief, `at`, wann (Ortszeit, `JJJJ-MM-TT HH:MM`);
  beide dürfen fehlen. `songs.kept` steht neueste zuerst. Fehlt `songs` ganz
  (ältere Ausgaben), heisst das „nichts geändert“, nicht „alle weg“.
- `iphone` sagt, was kessler auf dem iPhone von dem hat, was ihm vom
  Mac/Linux geschickt wurde (siehe „Musik aufs iPhone“): je Datei ihre
  Kennung (`key`) und ihr Stand (`stamp`). Nur das iPhone schreibt es; die
  anderen geben es unverändert weiter, bei zwei Fassungen gilt die mit dem
  größeren `changed`. Darf fehlen.
- `gone` sind Grabsteine: was jemand entfernt hat und wann. Älter als 180 Tage
  dürfen sie wegfallen.

## Zusammenführen

Jede Seite führt für sich dasselbe Buch: zu jedem Sender und Podcast, wann er
zuletzt hinzugefügt, umbenannt oder entfernt wurde (`changed`), und für die
Reihenfolge der Sender, wann sie zuletzt geändert wurde.

1. Alle Schlüssel aus dem eigenen Buch und aus der Datei zusammen nehmen.
2. Je Schlüssel gewinnt der Eintrag mit dem **größeren `changed`**. Bei
   Gleichstand gewinnt „da“ vor „weg“.
3. Gewinnt ein „da“ aus der Datei über einen eigenen Eintrag, werden seine
   Felder übernommen — leere oder fehlende Felder der Datei überschreiben aber
   nichts, was man selbst weiss (das iPhone kennt z. B. `codec` nicht).
4. Folgen: je `audio` gewinnt der Eintrag mit dem größeren `changed`, ganz
   (Stelle und gehört zusammen). Grabsteine gibt es hier nicht: eine Folge
   von vorn und ungehört ist `place: 0, heard: false`. Einträge, deren
   `changed` älter als 180 Tage ist, dürfen wegfallen. `changed` wird nur bei
   einem echten Wechsel gesetzt — gehört/ungehört, und die Stelle beim Anhalten
   oder Verlassen einer Folge, nicht jede Sekunde beim Spielen.
5. Gemerkte Lieder wie Sender (Regel 2, mit Grabsteinen); die Liste
   danach nach `at` absteigend, bei Gleichstand nach `changed`.
6. Reihenfolge der Sender: die Liste der Seite mit dem größeren `order`; was
   darin fehlt, kommt in der Reihenfolge der anderen Seite hinten dran.
7. Ergebnis übernehmen, ins eigene Buch schreiben, und die Datei neu schreiben,
   wenn sie sich davon unterscheidet.

Dass Uhren ein paar Sekunden auseinander gehen, ist egal: es geht um Änderungen,
die Minuten bis Tage auseinander liegen.

## Wann

- beim Start, beim Zurückkommen in den Vordergrund (iphone) bzw. wenn das
  Fenster den Fokus bekommt (mac/linux),
- ein paar Sekunden nach einer eigenen Änderung,
- auf dem mac/linux zusätzlich, wenn sich die Datei ändert (alle 30 s nachsehen
  genügt).

## Schreiben

Erst in `kessler-sync.json.tmp` im selben Ordner, dann umbenennen — so liest
niemand eine halbe Datei. Auf dem iPhone über `NSFileCoordinator`, damit
iCloud Drive die Datei vorher herunterlädt und nachher hochlädt.

Fehlt die Datei, wird sie mit dem eigenen Stand angelegt. Ist sie nicht lesbar
(kaputt, halb abgeglichen), wird sie nicht überschrieben; das Menü sagt
„datei nicht lesbar“.

## Musik aufs iPhone

Auf dem Mac/Linux legt „aufs iphone“ (Rechtsklick auf Titel, Album,
Künstler:in) die Dateien in den Ordner **`zum iphone`** neben
`kessler-sync.json`, geordnet als `<album-interpret>/<album>/<datei>` (ohne
Album-Interpret der Interpret; Zeichen, die ein System nicht mag, als `_`).
Eine Datei wird erst unter einem versteckten Namen (`.<name>.part`)
geschrieben und dann umbenannt; mit dem Album geht sein Bild (`cover.jpg`,
`folder.jpg` …) mit. Was das iPhone nicht spielt (Ogg Vorbis, WMA), bleibt
draussen.

Neben jeder Datei liegt, ebenfalls versteckt, ihre Marke
`.<name>.kessler`: `{"key":"…","stamp":"…"}`. `key` sind die ersten 16
Hex-Zeichen des SHA-1 des Pfads der Datei auf dem Rechner — dieselbe Datei,
was auch ihre Tags sagen; `stamp` ist `<größe>-<änderungszeit in
sekunden>`, geänderte Tags geben einen neuen. Was das iPhone laut
`iphone.has` schon mit demselben `stamp` hat, wird gar nicht erst
hingelegt.

Das iPhone schaut bei jedem Abgleich in `zum iphone`, holt jede nicht
versteckte Datei (über `NSFileCoordinator`, so lädt iCloud Drive sie erst
herunter) in seine eigene Mediathek an dieselbe Stelle unter seinem
Dokumente-Ordner, löscht sie und ihre Marke im Ordner und danach die leeren
Unterordner. Es merkt sich je `key` den `stamp` und wo die Datei liegt. Hat
es dieselbe Datei mit demselben `stamp` schon, kopiert es nichts und löscht
nur im Ordner. Kommt eine Datei mit bekanntem `key` an eine andere Stelle
(Interpret oder Album umbenannt), löscht es die alte Fassung, mit Bild und
leeren Ordnern. Beim nächsten Abgleich steht in `iphone.has`, was es hat —
nur Dateien, die noch da sind; eine auf dem iPhone gelöschte darf wieder
kommen.

## Musik im WLAN (beta)

Statt über den Ordner geht „aufs iphone“ auch direkt im Heimnetz (Mac/Linux:
menü → allgemein → aufs iphone → weg: wlan (beta); iPhone: menü → musik →
im wlan). Dann wird nichts kopiert und kein Ordner gebraucht.

Solange Titel warten (und bis 20 s danach), kündigt kessler auf dem Rechner
per Bonjour einen Dienst **`_kessler._tcp`** an (Name „kessler“, TXT `v=1`)
und antwortet dort mit schlichtem HTTP/1.0, nur Adressen des lokalen Netzes
(privat, link-lokal, Loopback):

- `GET /list` → `{"files":[{"id":1,"path":"<interpret>/<album>/<datei>","size":12345,"key":"…","stamp":"…"}]}`,
  `path` geordnet wie unter `zum iphone`, `key` und `stamp` wie in der
  Marke dort (fehlen bei älteren Ausgaben);
- `GET /file/<id>` → die Datei, so wie sie in der Mediathek liegt;
- `GET /done/<id>` → `204`; die Datei wartet nicht mehr.

Das iPhone sucht den Dienst nur, solange die App vorn ist und der Schalter
an. Es schreibt jede Datei erst unter einem versteckten Namen (`.<name>.part`)
an dieselbe Stelle unter seinem Dokumente-Ordner, prüft die Grösse, benennt
um und meldet dann `/done`. Hat es die Datei mit demselben `key` und
`stamp` schon, meldet es gleich `/done`, ohne sie zu laden; eine neue
Fassung an anderer Stelle ersetzt die alte wie oben. Was das iPhone laut
`iphone.has` schon hat, bietet der Rechner gar nicht erst an, wenn er einen
Abgleich-Ordner kennt. Was warten bleibt (kessler zu, Netz weg), ist
beim nächsten Mal wieder in der Liste; ohne kessler auf dem Rechner wartet
nichts mehr.
