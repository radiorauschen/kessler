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

- mac/linux: `sync_folder` in den Einstellungen (menü → allgemein → über cloud-ordner abgleichen),
  z. B. `~/Library/Mobile Documents/com~apple~CloudDocs/kessler`.
- iphone: menü → kessler → über cloud-ordner abgleichen → abgleich-ordner wählen (über die Dateien-App,
  derselbe Ordner in iCloud Drive). Die App merkt ihn sich als Lesezeichen.

Gewählt wird nur der **Ort** (etwa iCloud Drive), auf allen Geräten derselbe;
den Ordner darin findet kessler selbst, überall nach denselben Regeln
(`SyncPlace` auf dem iPhone, `sync::settle` auf mac/linux), die erste gilt:

1. Heisst der gewählte Ordner „kessler abgleich“ (gross oder klein), ist er
   es selbst.
2. Ein Unterordner „kessler abgleich“, in dem `kessler-sync.json` liegt (auch
   als `.kessler-sync.json.icloud`, noch in der Cloud). Er geht einer Datei im
   Ort selbst vor: die stammt von einem kessler desktop bis 1.5.595, das den
   gewählten Ordner nahm, wie er war.
3. Liegt die Datei im gewählten Ordner, ist er es selbst.
4. Ein anderer Unterordner mit der Datei, der erste nach dem Namen, gleich wie
   er heisst. Links zählen nicht.
5. Der Unterordner „kessler abgleich“, auch ohne Datei.
6. Ist der gewählte Ordner leer (ausser Verstecktem) und nicht iCloud Drive
   selbst (`com~apple~CloudDocs`) oder „Auf meinem iPhone“ (`File Provider
   Storage`), ist er es selbst.
7. Sonst legt kessler „kessler abgleich“ darin an, in jeder Sprache so.

Ein schon gewählter Ordner bleibt, wie er ist. Liegt darin ein „kessler
abgleich“ mit einer Datei (das iPhone war zuerst da, ein älteres kessler
desktop nahm danach denselben Ort), bietet mac/linux im Menü an, dorthin zu
wechseln; die alte Datei bleibt liegen. Auf dem iPhone wird der Ordner
der App selbst nicht genommen: ihn sieht kein anderes Gerät.

Im selben Ordner liegen neben `kessler-sync.json` der Ordner `zum iphone`
(siehe „Musik aufs iPhone“), der Ordner `künstler` (siehe „Künstler:innen
aus kessler desktop“) und `kessler-wlan.json`, der Schlüssel für
„Musik im WLAN“ (siehe dort).

Der Ordner gehört nur den eigenen Geräten und wird **nicht mit anderen
geteilt**: Wer darin schreiben kann, kann Sender und Podcasts unterschieben —
auch Bild- und Feed-Adressen, die beim Laden als Zählpixel taugen — und kann
`kessler-wlan.json` lesen, sich also im WLAN als eines der eigenen iPhones
ausgeben und Musik vom Mac holen (als Mac ausgeben kann er sich nicht mehr,
siehe „Musik im WLAN“).
Adressen im eigenen Netz bleiben trotzdem erlaubt (ein Sender von zu Hause);
auf dem iPhone sagt es menü → kessler → über cloud-ordner abgleichen kurz.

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
  größeren `changed`. Darf fehlen. **Ein iPad** gleicht alles andere ab wie
  ein iPhone, gibt `iphone` aber auch nur unverändert weiter und lässt
  `zum iphone` in Ruhe: was dort liegt, liegt nur einmal da und geht, sobald
  es geholt ist, es fehlte also dem iPhone. Musik kommt aufs iPad vorerst
  nur im WLAN; später braucht jedes Gerät seinen eigenen Ordner, seine
  eigene Liste und in kessler desktop die Wahl des Ziels.
- `gone` sind Grabsteine: was jemand entfernt hat und wann. Älter als 180 Tage
  dürfen sie wegfallen.

### Was beim Lesen gilt

Die Datei kommt von woanders und wird nicht blind übernommen:

- Zeiten (`changed`, `order`, `iphone.changed`) mehr als einen Tag nach der
  eigenen Uhr gelten als jetzt + 1 Tag — sonst gewönne ein Eintrag aus der
  Zukunft ewig. Ein Eintrag mit negativer Zeit fällt weg (`order` negativ:
  0).
- `place` unter 0 gilt als 0. Über einer Woche (604800 s) ist es keine
  Stelle: Mac/Linux lässt den Eintrag fallen, das iPhone begrenzt ihn auf
  eine Woche. `bitrate` über 100000 gilt als unbekannt.
- Zahlen jenseits von 64 Bit (z. B. `9223372036854775807` oder `1e999`)
  führen zu keinem Absturz, sondern werden so begrenzt.
- Adressen: nur `http://` und `https://`, ohne Leer- und Steuerzeichen,
  höchstens 2048 Zeichen. Ein Sender ohne solche `url`, ein Podcast ohne
  solchen `feed` fällt weg.
- Was ohne Klick geladen wird — `artwork` der Podcasts, `favicon` und
  `homepage` der Sender —, nur aus dem Internet, nicht aus dem eigenen Netz:
  kein `localhost`, keine Namen nur des Heimnetzes (`.local`, `.lan`,
  `.home`, `.internal`, `home.arpa`, `fritz.box`, ein Name ohne Punkt), keine
  privaten, Loopback-, Link-Local- oder Multicast-Adressen (IPv4 und IPv6,
  auch `100.64.0.0/10`, eingebettet in IPv6), keine Zahl, die anders
  geschrieben eine Adresse wäre (`3232235777`, `0xc0a80001`, `192.168.1`).
  Sonst liesse eine Datei jede Seite Anfragen an einen Router oder ein Gerät
  zu Hause schicken. Ein solches Bild oder eine solche Seite bleibt leer.
  Sender und Feeds im eigenen Netz bleiben: ein Sender spielt erst, wenn man
  ihn wählt, und einen solchen Feed liest kessler nur, wenn man den Podcast
  öffnet (nicht beim Lesen aller Feeds). Nachgeschlagen wird nichts: ein
  öffentlicher Name, der nach Hause zeigt, fällt nicht auf. Geschrieben wird
  ebenso nur, was diese Regeln erfüllt.
- Höchstens 2000 Sender, 2000 Podcasts (je `kept`/`followed` und `gone`),
  20000 Folgen, 5000 Lieder (je `kept` und `gone`) und 100000 Einträge unter
  `iphone.has`; was danach steht, wird nicht gelesen. Texte (Namen, Titel,
  Angaben) höchstens 1000 Zeichen, länger wird gekürzt.
- Alle Feeds zugleich werden nur ein paar auf einmal gelesen (Mac/Linux 4,
  iPhone 6), der Rest wartet.
- Die Hilfsdateien im Ordner (`kessler-sync.json.tmp`,
  `kessler-wlan.json.tmp`) werden jedes Mal neu angelegt, nie durch einen
  Link hindurch geschrieben, der dort liegt.
- `kessler-sync.json` und `kessler-wlan.json` werden nur als gewöhnliche
  Datei gelesen, nie durch einen Link (er könnte auf etwas zeigen, das nie
  endet), und nie über ihre Grenze hinaus. Liegt unter `künstler` ein Link,
  folgt Mac/Linux ihm nicht, sondern nimmt ihn weg und legt einen echten
  Ordner an; darin räumt es nur Bilder mit seinen eigenen Namen weg.
- Eine Datei über 8 MB, auf Mac/Linux auch JSON tiefer als 64 Ebenen, gilt als nicht lesbar
  (und wird nicht überschrieben).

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
   Heisst ein **Podcast** auf beiden Seiten bei gleichem `changed` anders
   (Titel, Autor, Bild), gilt die Datei: umbenennen kann ihn niemand, und
   behielte jede Seite ihre Worte, schrieben sie die Datei ewig abwechselnd.
   Titel und Autor werden beim Lesen von Zeichen wie `&amp;` befreit, die
   ältere Ausgaben stehen liessen; nur deshalb wird die Datei nicht neu
   geschrieben.
4. Folgen: je `audio` gewinnt der Eintrag mit dem größeren `changed`, ganz
   (Stelle und gehört zusammen). Grabsteine gibt es hier nicht: eine Folge
   von vorn und ungehört ist `place: 0, heard: false`. Einträge, deren
   `changed` älter als 180 Tage ist, dürfen wegfallen. `changed` wird nur bei
   einem echten Wechsel gesetzt — gehört/ungehört, und die Stelle beim Anhalten
   oder Verlassen einer Folge, nicht jede Sekunde beim Spielen. Steht eine
   Folge pausiert, wird ihre Stelle nicht erneut geschrieben. Bringt der
   Abgleich für die Folge, die gerade pausiert geladen ist, eine andere
   Stelle, springt der Player dorthin; sonst schriebe er beim Weiterspielen
   die alte Stelle als neueste Änderung zurück. Die Folge, die gerade
   spielt, behält ihre eigene Stelle — ausser sie wurde vor weniger als
   30 s weitergespielt: dann stand sie noch, wo sie zuvor gelassen wurde.
8. Was eine Seite selbst führt (Mac/Linux: `podcasts.toml`), wird nur
   zurückgeschrieben, wenn seit dem Lesen nichts anderes hineingeschrieben
   wurde; sonst wird neu gelesen und neu zusammengeführt. Das iPhone führt
   alles auf einem Faden zusammen und beobachtet die Datei, solange die App
   vorn ist (dazu ein zweiter Lauf 20 s nach dem Öffnen): eine Stelle, die
   iCloud erst nach dem ersten Lauf bringt, kommt so gleich an.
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
versteckte Datei, die der Regel unten genügt, (über `NSFileCoordinator`, so lädt iCloud Drive sie erst
herunter) in seine eigene Mediathek an dieselbe Stelle unter seinem
Dokumente-Ordner, löscht sie und ihre Marke im Ordner und danach die leeren
Unterordner. Es merkt sich je `key` den `stamp` und wo die Datei liegt. Hat
es dieselbe Datei mit demselben `stamp` schon, kopiert es nichts und löscht
nur im Ordner. Kommt eine Datei mit bekanntem `key` an eine andere Stelle
(Interpret oder Album umbenannt), löscht es die alte Fassung, mit Bild und
leeren Ordnern. Beim nächsten Abgleich steht in `iphone.has`, was es hat —
nur Dateien, die noch da sind; eine auf dem iPhone gelöschte darf wieder
kommen.

### Wohin eine Datei darf

Für den Ordner und das WLAN gilt dieselbe Regel für `path` (bzw. den Pfad
unter `zum iphone`); was ihr nicht genügt, wird nicht geholt und bleibt, wo es
ist:

- mindestens drei Teile, `<interpret>/<album>/<datei>`;
- kein Teil leer, `.`, `..` oder versteckt (mit `.` am Anfang), auch die
  Ordner nicht;
- keine symbolischen Links, weder im Ordner noch unterwegs auf dem iPhone;
- nur Musik, die kessler spielt (mp3, m4a, aac, alac, flac, wav, aiff, caf,
  opus, ogg …), und Bilder eines Albums: `cover`, `folder` oder `front` als
  jpg, jpeg oder png;
- ein vorhandener Ordner wird nie ersetzt, nur eine vorhandene Datei.

Ein Platzhalter `.<name>.icloud` steht für `<name>`; ergibt er keinen echten
Namen (`..icloud`), wird er übergangen.

## Künstler:innen aus kessler desktop

Was kessler desktop über Künstler:innen gesammelt hat — Texte, Angaben,
ähnliche Künstler:innen, Links, eigene Notizen und die Bilder —, kann das
iPhone zeigen, statt selbst nachzuschlagen. Es ist die eigene Sammlung aus
kessler desktop, kopiert nur zwischen den eigenen Geräten über den
eigenen Ordner; die Bilder darin stammen, woher kessler desktop sie hat
(auch Deezer, auch von Hand gewählte), und werden auf dem iPhone nur
gezeigt, nie weitergegeben. Ist es auf dem iPhone aus (Vorgabe), fragt das
iPhone wie bisher selbst MusicBrainz und Wikipedia und nennt die Quelle.

Eingeschaltet wird es auf dem iPhone (menü → musik → künstler:innen →
quelle: aus kessler desktop; das Menü sagt dort, wie es herkommt). Das iPhone
sagt es in der Datei:

```json
"iphone": { "changed": 1764230000, "has": { … }, "artists": true }
```

`artists` fehlt oder ist `false`: kessler desktop legt nichts hin und nimmt
einen vorhandenen Ordner `künstler` wieder weg. `true`: es legt neben
`kessler-sync.json` den Ordner **`künstler`** an,

```
künstler/kessler-künstler.json
künstler/<schlüssel>.jpg
```

und hält ihn bei jedem Abgleich auf dem Stand (nur, wenn sich in seiner
Sammlung etwas geändert hat). Das iPhone schreibt in diesen Ordner nie.

```json
{
  "format": 1,
  "by": "mac",
  "artists": [
    {
      "name": "Coil",
      "kind": "gruppe",
      "jobs": [ "Q486748" ],
      "form": "f",
      "origin": "london",
      "active": "1982–2004",
      "disambiguation": "",
      "style": "industrial, experimental",
      "about": [ { "lang": "de", "text": "Coil war …", "from": "wikipedia" } ],
      "note": "",
      "similar": [ { "name": "Current 93", "weight": 1.0 } ],
      "links": [ { "label": "wikipedia", "url": "https://de.wikipedia.org/wiki/Coil" } ],
      "picture": "0123456789abcdef.jpg",
      "stamp": "38211-1764000000"
    }
  ]
}
```

- `name` so, wie die Mediathek des Rechners den Namen schreibt; das iPhone
  findet die Künstler:in ohne Gross-/Kleinschreibung und Akzente.
- `kind`, `origin`, `active`, `style`: das eigene Wort aus kessler desktop,
  wo eins eingetragen ist, sonst das gefundene. `note` die eigene Notiz.
- `jobs`, `form` nur bei Personen: was sie machen, als Nummern der Berufe
  bei Wikidata (P106, höchstens 60, auch die ohne Musik), und wie sie
  angesprochen werden (`f`, `m`, sonst nicht da). Das iPhone hat die Worte
  selbst, in seiner Sprache, und sagt sie statt „person“; es nimmt nur `Q`
  und Ziffern.
- `about` je Sprache ein Text und woher er ist (`wikipedia`, `last.fm`);
  das iPhone zeigt den in seiner Sprache, sonst den ersten. Ist er aus der
  Wikipedia, steht darunter weiter „aus der wikipedia · cc by-sa 4.0“.
- `similar` höchstens 30, die ähnlichsten zuerst, `weight` 0 bis 1 (0:
  unbekannt).
- `picture` das quadratische Bild (400 × 400 JPEG), `<16 hex>.jpg` neben der
  Datei; `stamp` `<grösse>-<änderungszeit>`: nur ein neuer holt das Bild
  noch einmal. Geschrieben erst als `.<name>.part`, dann umbenannt; Bilder,
  die keine Künstler:in mehr nennt, gehen aus dem Ordner.
- Nur, wer etwas hat (Text, Angaben, Bild, ähnliche, Notiz), steht in der
  Datei.

Was gilt, wenn das iPhone liest — wer in den Ordner schreiben kann, kann
sich als kessler desktop ausgeben, darum nimmt das iPhone daraus nur Text
und Bilder, nie etwas, das ausgeführt oder als Pfad genommen würde:

- Die Datei nur als gewöhnliche Datei (kein Link), höchstens 16 MB, als
  JSON gelesen; was darin steht, ist nur Text zum Zeigen (nie Markdown oder
  HTML). Höchstens 20000 Künstler:innen, Namen und Angaben höchstens 1000
  Zeichen, Texte 20000, höchstens 30 ähnliche, 20 Links, nur
  `http://`/`https://` (geöffnet nur im Browser, wie jeder Link der App).
- Ein Bild nur mit dem Namen `<16 hex>.jpg` (klein geschrieben, kein Pfad),
  nur als gewöhnliche Datei, höchstens 2 MB, nur wenn es mit den Bytes eines
  JPEG beginnt, sich als genau ein JPEG lesen lässt und sein Kopf höchstens
  4096 × 4096 Pixel sagt (gelesen, bevor etwas entpackt wird). Dann wird es
  auf dem iPhone neu gezeichnet (höchstens 400 px) und als eigenes JPEG
  gespeichert: auf dem iPhone liegen nie die Bytes aus dem Ordner.
  Höchstens 5000 Bilder (etwa 200 MB), was darüber geht, bleibt draussen.
- Das iPhone kopiert Datei und Bilder zu sich (Application Support, nicht
  im Backup) und zeigt sie von dort; ausgeschaltet löscht es seine Kopien.

## Musik im WLAN (beta)

Statt über den Ordner geht „aufs iphone“ auch direkt im Heimnetz (Mac/Linux:
menü → musik → musik aufs iphone → weg: wlan (beta); iPhone: menü → musik →
im wlan). Dann wird nichts kopiert. Seit **Format 3** (TXT `v=3`):

- **Verschlüsselt.** Jede Verbindung läuft über TLS 1.3. Wer im WLAN mithört,
  sieht nicht, welche Musik übertragen wird.
- **Der Mac ist an seinem Fingerabdruck erkannt.** Er hat eine dauerhafte
  Identität (Schlüssel und selbst signiertes Zertifikat); das iPhone glaubt
  nur Macs, deren Fingerabdruck es kennt.
- **Das iPhone weist sich mit einem Schlüssel aus** (HMAC über jede Anfrage,
  innerhalb von TLS). Den Schlüssel und den Fingerabdruck bekommt es auf
  einem von zwei Wegen:
  - **über den Abgleich-Ordner** (`kessler-wlan.json`, wie bisher, jetzt mit
    den Fingerabdrücken), ohne weiteres Zutun; oder
  - **durch Koppeln** ohne Abgleich-Ordner: einmal eine Zahl vergleichen,
    danach erkennen sich Mac und iPhone von selbst. Dann hat jedes iPhone
    sein eigenes Geheimnis und lässt sich einzeln entkoppeln.
- **Kein Rückfall.** Unverschlüsselt (`v=2`, `v=1`) spricht das iPhone nicht
  mehr an, und kein Wort aus dem Netz bringt es dazu.

Fremde im selben WLAN bekommen nichts, können nichts aufs Telefon legen und
nicht mitlesen.

Schreibweise unten: `‖` hängt Bytes aneinander; `"…"\0` sind die
ASCII-Bytes des Wortes und danach ein Nullbyte; Hex immer klein, ohne
Trenner. Alle Längen sind fest, ausser beim Namen am Ende.

### Die Identität des Macs

- Ein Schlüsselpaar **P-256** (ECDSA), einmal erzeugt und behalten, dazu
  ein selbst signiertes X.509-Zertifikat: Subject und Issuer nur `CN=kessler`,
  keine weiteren Namen, keine Rechner- oder Benutzernamen, keine Seriennummer
  mit Bedeutung (zufällig), Gültigkeit beliebig lang. Das iPhone prüft nur
  den öffentlichen Schlüssel, nicht Kette, Namen oder Datum.
- Schlüssel und Zertifikat liegen **nur auf dem Mac** (im Einstellungsordner
  von kessler, nur für den Benutzer lesbar), **nie** im Abgleich-Ordner.
- **Fingerabdruck** `fp` = SHA-256 über das DER des
  `SubjectPublicKeyInfo` (SPKI) des Zertifikats, 32 Bytes, geschrieben als
  64 Hex-Zeichen. Für P-256 ist das SPKI immer 91 Bytes:
  `3059301306072a8648ce3d020106082a8648ce3d030107034200` ‖ `04` ‖ X ‖ Y.
  Ein anderer Schlüsseltyp wird nicht angenommen.
- Zum Wiedererkennen für Menschen zeigen beide Seiten die ersten acht
  Hex-Zeichen in zwei Gruppen: `mac 9cc7 9a61`. Das ist nur ein Name, keine
  Sicherheit.
- Eine neue Identität (Mac: „neue identität“) macht alle Kopplungen
  ungültig und nimmt den alten Fingerabdruck aus `kessler-wlan.json`.

### Die Verbindung

- **TLS 1.3**, nichts darunter; das iPhone setzt Mindest- und
  Höchstversion auf 1.3.
- **ALPN `kessler/3`**: das iPhone bietet nur dieses an, der Mac muss es
  wählen; ohne ausgehandeltes `kessler/3` bricht das iPhone ab.
- SNI `kessler` (der Mac beachtet es nicht; so geht kein Name des Macs mit).
- Kein Zertifikat des iPhones: es weist sich mit dem HMAC aus (unten).
- Das iPhone prüft im `sec_protocol_options_set_verify_block`: Blatt-Zertifikat
  hat einen P-256-Schlüssel, `fp` steht in der Liste der bekannten Macs
  (gekoppelt oder aus dem Ordner). Sonst wird die Verbindung abgelehnt, bevor
  ein Byte der Anfrage geht. Dass der Mac den privaten Schlüssel hat,
  beweist er im TLS-Handshake (CertificateVerify).
- Einzige Ausnahme: die Verbindung zum **Koppeln**. Dort nimmt das iPhone
  jedes P-256-Zertifikat an, merkt sich `fp` und lässt ihn in die Zahl
  eingehen; bestätigt ist er erst durch den Vergleich. Auf dieser Verbindung
  gehen nur die Nachrichten der Kopplung, keine Anfrage nach Musik.
- Danach wie bisher: HTTP/1.0, eine Anfrage je Verbindung,
  `Connection: close`.

### Dienst

Solange Titel warten (und bis 20 s danach) **oder ein Kopplungsfenster offen
ist**, kündigt kessler per Bonjour **`_kessler._tcp`** an (Name „kessler“),
TXT **`v=3`**, im Kopplungsfenster dazu **`pair=1`**. Nur Adressen des lokalen
Netzes (privat, link-lokal, Loopback). Der Fingerabdruck steht **nicht** im
TXT (er würde den Mac im ganzen Netz kenntlich machen); das iPhone verbindet
sich mit jedem `v=3` und lässt einen unbekannten Mac nach dem Handshake
liegen.

Das iPhone spricht nur `v=3` an. `v=2` und `v=1` werden übergangen, auch wenn
kein anderer Mac da ist.

### Der Schlüssel im Ordner: `kessler-wlan.json`, Format 2

Neben `kessler-sync.json`:

```json
{"format":2,"key":"<64 hex = 32 zufallsbytes>","macs":["<64 hex fp>", "…"]}
```

- `key` wie bisher (K, 32 Bytes aus einem sicheren Zufall); `macs` die
  Fingerabdrücke aller Macs/Linux-Rechner, die diesen Ordner benutzen.
- Nur Mac/Linux schreiben die Datei, das iPhone **nie**. Ein Rechner, der die
  Datei in Format 1 vorfindet, macht Format 2 daraus und **behält `key`**.
  Fehlt sein Fingerabdruck in `macs`, hängt er ihn an; die anderen lässt er
  stehen (ausser seinem eigenen alten nach „neue identität“). Höchstens 16
  Einträge; das iPhone liest nicht mehr.
- Das iPhone liest sie bei jedem Abgleich (über `NSFileCoordinator`) und hält
  `key` und `macs` im Schlüsselbund, nur auf diesem Gerät
  (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`). Eine geänderte Datei
  ersetzt beides.
- Format 1 (ohne `macs`): kein WLAN über den Ordner, das Menü sagt „kessler
  auf dem mac erneuern“. Format grösser als 2, kaputt oder fehlend: kein WLAN
  über den Ordner. Eine Kopplung geht trotzdem.

### Koppeln (ohne Abgleich-Ordner)

Nach dem Muster der Numeric Comparison von Bluetooth Secure Simple Pairing:
beide Seiten rechnen aus dem Verlauf eine sechsstellige Zahl. Hat sich
jemand dazwischen geschaltet, sind die Zahlen verschieden; das Commitment des
Macs verhindert, dass ein Angreifer die Zahl durch Probieren passend macht.

#### Das Kopplungsfenster

- Man öffnet es am Mac („iphone koppeln…“). Es gilt **2 Minuten** ab dem
  Öffnen; der Mac kündigt solange `pair=1` an.
- **Eine Kopplung zur Zeit.** Meldet sich ein zweites Gerät, während eine
  läuft, bekommt es `409` und sonst nichts — und der Mac merkt sich das für
  die Frage am Ende („noch ein gerät wollte koppeln“).
- Nach **3 abgebrochenen Versuchen** schliesst das Fenster, ebenso nach einer
  gelungenen Kopplung. Als Versuch zählt jede Kopplung, die bis `hello` kam
  und nicht gelang (falsche Zahl oder „keine passt“ am Mac, „nein“ am
  iPhone, falsche Bestätigung, Verbindung weg).
- Ohne offenes Fenster antwortet der Mac auf `/pair` mit `403`.
- Jeder Versuch nimmt neue X25519-Schlüssel und neue Nonces, auf beiden
  Seiten.

#### Ablauf auf der Leitung

Das iPhone schickt über die TLS-Verbindung `GET /pair HTTP/1.0` (mit
`Host: kessler`, ohne `X-Kessler-Auth`). Der Mac antwortet `403` (kein
Fenster), `409` (es läuft schon eine) oder `HTTP/1.0 200 OK` mit leerem Kopf.
Danach schicken beide **Zeilen**: je ein JSON-Objekt in UTF-8, mit `\n`
abgeschlossen, höchstens 1024 Bytes, Bytes als Hex. Unbekannte Felder werden
übergangen. Jede Seite darf jederzeit `{"step":"abort"}` schicken und
schliessen; eine geschlossene Verbindung ist ein Abbruch.

| # | wer | Zeile |
| --- | --- | --- |
| 1 | iPhone | `{"step":"hello","pk":"<pkP, 64 hex>"}` |
| 2 | Mac | `{"step":"commit","pk":"<pkM, 64 hex>","commit":"<C, 64 hex>"}` |
| 3 | iPhone | `{"step":"nonce","nonce":"<nP, 32 hex>"}` |
| 4 | Mac | `{"step":"nonce","nonce":"<nM, 32 hex>"}` |
| 5 | iPhone | gleich danach `{"step":"confirm","name":"<name>","mac":"<cP, 64 hex>"}` — das iPhone zeigt jetzt seine Zahl |
| 6 | Mac | nach der richtigen Zahl am Mac `{"step":"confirm","mac":"<cM, 64 hex>"}`, sonst `{"step":"abort"}` |
| 7 | iPhone | nach „ja, koppeln“ am iPhone `{"step":"done"}`, sonst `{"step":"abort"}` |

Der Mac schickt `nM` (4) erst, nachdem `nP` (3) da ist. Das iPhone prüft nach
4 das Commitment in konstanter Zeit; stimmt es nicht, bricht es ab, ohne eine
Zahl zu zeigen. Der Mac prüft `cP` (5), bevor er Zahlen zeigt; das iPhone
prüft `cM` (6), bevor es fragt. Gespeichert wird erst mit `done` (7): das
iPhone, bevor es `done` schickt, der Mac, wenn es ankommt. Geht `done`
verloren, hat nur das iPhone die Kopplung; beim ersten `401` löscht es sie
wieder (siehe Entkoppeln).

#### Die Bytes

- `skP`, `skM`: X25519-Geheimschlüssel, je 32 Zufallsbytes (CryptoKit
  `Curve25519.KeyAgreement.PrivateKey`, Mac `x25519_dalek::EphemeralSecret`).
  `pkP`, `pkM`: die öffentlichen, je 32 Bytes.
- `nP`, `nM`: je 16 Zufallsbytes.
- `fp`: 32 Bytes, der Fingerabdruck des Zertifikats **dieser** Verbindung
  (das iPhone nimmt den, den es im Handshake gesehen hat; der Mac seinen
  eigenen).
- **Commitment**
  `C = SHA-256("kessler-pair/1 commit"\0 ‖ pkM ‖ pkP ‖ nM)`.
- **Verlauf** `V = pkP ‖ pkM ‖ nP ‖ nM ‖ fp`, genau 128 Bytes.
- **Zahl**
  `SAS = SHA-256("kessler-pair/1 sas"\0 ‖ V)`; die ersten 4 Bytes als
  vorzeichenlose Zahl, big-endian, mod 1 000 000, sechsstellig mit führenden
  Nullen. Gezeigt in zwei Dreiergruppen: `425 168`.
- **Gemeinsames Geheimnis** `Z = X25519(skP, pkM) = X25519(skM, pkP)`, 32
  Bytes. Ist `Z` ganz null (ein Schlüssel kleiner Ordnung), bricht die Seite
  ab (`was_contributory()` auf dem Mac; auf dem iPhone selbst geprüft).
- **Schlüssel**
  `kP ‖ kM ‖ S = HKDF-SHA256(salt = leer, ikm = Z, info = "kessler-pair/1 keys"\0 ‖ V, L = 96)`,
  je 32 Bytes. `kP` und `kM` nur für die Bestätigungen, `S` das dauerhafte
  Geheimnis dieses iPhones bei diesem Mac. Nichts davon geht über die
  Leitung.
- **Name** des iPhones: UTF-8 in NFC, 1 bis 32 Zeichen und höchstens 64 Bytes,
  ohne Steuerzeichen, vorne und hinten ohne Leerraum; voreingestellt
  `iphone`, im iPhone frei wählbar (menü → musik → name dieses iphones).
  Der Mac weist anderes ab.
- **Bestätigung des iPhones**
  `cP = HMAC-SHA256(kP, "kessler-pair/1 phone"\0 ‖ V ‖ name)`.
- **Bestätigung des Macs**
  `cM = HMAC-SHA256(kM, "kessler-pair/1 mac"\0 ‖ V ‖ name)`.
- Beide Bestätigungen werden in konstanter Zeit verglichen.

Warum `fp` in `V`: Wer sich dazwischen schaltet, muss dem iPhone ein
eigenes Zertifikat zeigen. Dessen `fp` geht in die Zahl des iPhones ein, der
echte in die des Macs — die Zahlen sind verschieden, auch wenn alles andere
durchgereicht würde. `fp` ist der Hash des SPKI statt des SPKI selbst, damit
`V` eine feste Länge hat.

#### Bedienung (Wahl am Mac)

1. Am Mac „iphone koppeln…“; der Mac zeigt das Fenster mit der verbleibenden
   Zeit und „dieser mac: 9cc7 9a61“.
2. Auf dem iPhone menü → musik → im wlan → „mit einem mac koppeln“. Es sucht
   `pair=1`; ist es genau einer, verbindet es sich (mehrere: „mehr als ein
   mac koppelt gerade“, es verbindet sich mit keinem).
3. Nach Schritt 5 zeigt das iPhone **seine Zahl**, der Mac den Namen des
   iPhones und **drei** Zahlen in zufälliger Reihenfolge: seine eigene und
   zwei zufällige (gleichverteilt, verschieden voneinander und von der
   eigenen schon in den ersten drei Ziffern), darunter „keine passt“. Hat sich
   im selben Fenster ein zweites Gerät gemeldet (`409`), steht darüber eine
   Warnung.
4. Man tippt am Mac die Zahl an, die auf dem iPhone steht. Eine falsche Zahl
   oder „keine passt“ → `abort`, beide Seiten brechen ab.
5. Nach der richtigen Zahl schickt der Mac `cM` und zeigt „angenommen —
   jetzt am iphone koppeln“. Das iPhone prüft `cM` und fragt „hat der mac
   die zahl angenommen?“ — „ja, koppeln“ und „nein“.
6. Nach „ja, koppeln“ speichert das iPhone und schickt `done`; der Mac
   speichert und zeigt „‚<name>‘ ist gekoppelt“. Fertig.

**Warum auch das iPhone noch einmal fragt:** Die Wahl am Mac schützt den Mac
— vor Fremden, die sich im Fenster melden, und vor jemandem dazwischen (er
findet die Zahl des iPhones nicht unter seinen drei). Das iPhone aber redet
im Angriffsfall nicht mit dem Mac, sondern mit dem Angreifer, und der kann
ihm `cM` schicken, wann er will. Was der Mensch am Mac getan hat, erfährt das
iPhone nur über ihn. Darum muss der Mensch es dem iPhone selbst sagen: Bei
einem Angriff steht am Mac „andere zahl — abgebrochen“ oder noch die Wahl,
nie „angenommen“. Die Frage ist kein blindes „stimmt“: sie fragt nach etwas,
das man am Mac sieht.

Das iPhone wartet nach Schritt 5 auf den Mac bis zum Ende des Fensters
(höchstens 2 Minuten), nicht nur 30 s; ebenso der Mac auf `done`.

#### Speicher

- **iPhone:** je Mac ein Eintrag im Schlüsselbund, nur dieses Gerät
  (`kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`, nicht im Backup):
  `fp` als Konto, `S` als Wert, das Datum der Kopplung. Mehrere Macs gehen.
  Eine neue Kopplung mit demselben `fp` ersetzt die alte.
- **Mac:** im Einstellungsordner (nur für den Benutzer lesbar, nicht im
  Abgleich-Ordner) die Liste der gekoppelten iPhones: Name, Datum, `S`.
  Derselbe Name darf zweimal vorkommen.

#### Entkoppeln

- **Am Mac:** Eintrag löschen. Das iPhone bekommt danach `401`; kommt das über
  eine Verbindung, deren `fp` es gekoppelt hat, und war die Anfrage mit `S`
  unterschrieben, löscht es seinen Eintrag und sagt „der mac hat dieses
  iphone entkoppelt“. (Ein `401` kann nur vom echten Mac kommen, der `fp` ist
  geprüft.)
- **Am iPhone:** „entkoppeln“ löscht den Eintrag; ist der Mac gerade da,
  schickt es vorher `GET /forget` (mit `S` unterschrieben), der Mac löscht das
  iPhone und antwortet `204`. Ist er nicht da, bleibt dort ein Eintrag, den
  niemand mehr benutzen kann; man löscht ihn am Mac von Hand.
- Ein Mac, dessen `fp` nicht (mehr) bekannt ist, wird übergangen.

### Jede Anfrage ist unterschrieben

Wie bisher, mit neuem Wort. Für jede Anfrage (`/list`, `/file/<id>`,
`/done/<id>`, `/forget`) nimmt das iPhone eine neue Zufallszahl N, 16 Bytes
als 32 Hex-Zeichen, und schickt:

```
X-Kessler-Auth: <N>:<hex HMAC-SHA256(A, "kessler-wlan/3 request\n" + N + "\n" + pfad)>
```

`A` ist der Schlüssel des iPhones bei diesem Mac: `S`, wenn es mit dem Mac
(`fp`) gekoppelt ist, sonst `K` aus dem Ordner, wenn `fp` dort in `macs`
steht. Eine Kennung des iPhones geht nicht mit: der Mac prüft `K` und jedes
`S` der gekoppelten iPhones (in konstanter Zeit, ohne früh aufzuhören) und
nimmt den Schlüssel, der passt. Passt keiner: `401` und sonst nichts.
`/forget` gilt nur mit einem `S`.

### Die Anfragen

- `GET /list` → `{"files":[{"id":1,"path":"<interpret>/<album>/<datei>","size":12345,"key":"…","stamp":"…","sha256":"<64 hex>"}]}`,
  wie bisher, dazu

  ```
  X-Kessler-Proof: <hex HMAC-SHA256(A, "kessler-wlan/3 list\n" + N + "\n" + körper)>
  ```

  mit dem Schlüssel, der die Anfrage getragen hat. Innerhalb von TLS mit
  geprüftem `fp` ist das doppelt; es bleibt, weil es nichts kostet.
- `GET /file/<id>` → die Datei.
- `GET /done/<id>` → `204`.
- `GET /forget` → `204`; der Mac vergisst das iPhone, dessen `S` die Anfrage
  trug.
- `GET /pair` → siehe Koppeln.

### Prüfwerte

Feste Werte (Bytes fortlaufend):

| was | Wert |
| --- | --- |
| `skP` | `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f` |
| `skM` | `202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f` |
| `nP` | `404142434445464748494a4b4c4d4e4f` |
| `nM` | `505152535455565758595a5b5c5d5e5f` |
| P-256-Schlüssel des Macs (d) | `606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e7f` |

Daraus:

| was | Wert |
| --- | --- |
| SPKI | `3059301306072a8648ce3d020106082a8648ce3d03010703420004bf97d0ee1866aac6f80826ebadc42f3d81e1b6b8f298f5d3ebe7542b7cb483a7de8f14ddde9aa2e765b2e60ece60cfa1b095683a8f6f62af8bacee7f4dfa18ea` |
| `fp` | `9cc79a61219c3cadd63ba1b271cc122ca82e38d507405d55337e8a6d65087029` |
| `pkP` | `8f40c5adb68f25624ae5b214ea767a6ec94d829d3d7b5e1ad1ba6f3e2138285f` |
| `pkM` | `358072d6365880d1aeea329adf9121383851ed21a28e3b75e965d0d2cd166254` |
| `C` | `7296f576d8d336f37ed704938d661ea817eda0ca94b2fd187fbb60ad766ce162` |
| `Z` | `9663aa1da97e848a914a436d04163dfbb89178f107f1b5b77ed3854203382854` |
| `SAS` | `425168` |
| `SAS` mit einem anderen Zertifikat (d + 1) | `751709` |
| `kP` | `29ed75df0bf37f0fdecb7430dea8e88324cd29fc63837ac381796d357ed2ea2a` |
| `kM` | `6e096e619f48049e0d26e2d87b2e3a759030ea392f0805958cd42ab9da445671` |
| `S` | `915ba40c765ddd418c8297a6558be434c6ee70399932446ad1d439af34a43ffe` |
| `cP`, name `iphone` | `f33b61c924fc601c329fa7d8151e3289bf92aa52c4a0cff8a0c6a3b5111b4532` |
| `cM`, name `iphone` | `7bb54493c7736663468c6fd14afb3fee3ad3f62a6af8fe1987d0a5f2dfd6204e` |
| `cP`, name `küche` | `b616e28454295c4dbbb69ee93493de3798fee6d447e8a1469cc87916fbd75e4c` |

Anfragen mit N = `000102030405060708090a0b0c0d0e0f`:

| was | HMAC |
| --- | --- |
| mit `S`: Anfrage `/list` | `ddbec631715600fe0fd0e1418672e644deb90109c5f0473b1a0b1833477f0cfb` |
| mit `S`: Anfrage `/file/3` | `4713686c1f2c17ee3e568f473eb029d2b807d17e6bbfb38f16f606277573bc98` |
| mit `S`: Proof für `{"files":[]}` | `9bb4230796c6e9e0addee676d3dc6a1275968961d279fcf7945bb86b81a44101` |
| mit K = `00 01 … 1f`: Anfrage `/list` | `cfe4a0af504f7ae91b37083714dcb12897aa2c8190f13aa6e9ef252d621573bb` |
| mit K = `00 01 … 1f`: Proof für `{"files":[]}` | `99947deeaf2ba3f2497b76cce9a7f465c1a04dfdc8c626c85e2945743e11b9d0` |

Nachgerechnet mit einer zweiten Umsetzung (Python, nur Standardbibliothek;
SPKI mit OpenSSL, HKDF am Prüfwert aus RFC 5869, X25519 an RFC 7748). Auf
dem iPhone stehen sie als Test in `KesslerTests/WlanTests.swift`, auf dem Mac
als `cargo test`.

### Holen

Wie bisher. Das iPhone sucht den Dienst nur, solange die App vorn ist, der
Schalter an ist und es mindestens einen Mac kennt (gekoppelt oder aus dem
Ordner). Je Datei:

- nur, wenn `path` der Regel oben genügt, `size` zwischen 1 Byte und 2 GB
  liegt, `sha256` da ist und genug Platz frei ist (die Datei und 200 MB
  dazu);
- geschrieben erst unter einem versteckten Namen (`.<name>.part`) an dieselbe
  Stelle unter dem Dokumente-Ordner, der SHA-256 beim Empfang mitgerechnet;
- abgebrochen, sobald mehr Bytes kommen als `size`, und wenn 30 s lang nichts
  kommt (auch vor und nach dem Kopf); der Kopf einer Antwort höchstens 64 KB,
  `/list` höchstens 4 MB;
- nur bei gleicher Grösse und gleichem `sha256` umbenannt und dann `/done`
  gemeldet; sonst gelöscht, mit den dafür angelegten leeren Ordnern.

Hat es die Datei mit demselben `key` und `stamp` schon, meldet es gleich
`/done`, ohne sie zu laden; eine neue Fassung an anderer Stelle ersetzt die
alte wie oben. Was das iPhone laut `iphone.has` schon hat, bietet der Rechner
gar nicht erst an, wenn er einen Abgleich-Ordner kennt. Was warten bleibt
(kessler zu, Netz weg), ist beim nächsten Mal wieder in der Liste; ohne
kessler auf dem Rechner wartet nichts mehr.

### Übergang von `v=2`

- **Neuer Mac:** kündigt nur noch `v=3` an und spricht auf dem Port nur TLS;
  Klartext bekommt keine Antwort. Er macht aus `kessler-wlan.json` Format 2
  und behält `key`. Ein altes iPhone findet dann keinen Mac und kann die
  Datei nicht lesen („ohne schlüssel“) — es braucht die neue App.
- **Neues iPhone:** übergeht `v=2`; sieht es nur `v=2`, sagt das Menü „kessler
  auf dem mac ist zu alt“. Format 1 der Datei nimmt es nicht (ohne `fp` kann
  es den Mac nicht prüfen): „kessler auf dem mac erneuern“. Der gespeicherte
  Schlüssel aus Format 1 bleibt liegen, bis Format 2 kommt.
- **Kein Rückfall:** Das iPhone schickt `X-Kessler-Auth` und fragt nach Musik
  nur über TLS 1.3 mit `kessler/3` und geprüftem `fp`. Das TXT ist nur ein
  Hinweis: ein gefälschtes `v=2` oder `v=3` ändert daran nichts, ein Mac ohne
  TLS scheitert am Handshake. Es gibt keine Einstellung, die das lockert.

### Wogegen es hilft — und wogegen nicht

| wer | hilft? |
| --- | --- |
| **Wer im WLAN mithört** | Ja: TLS 1.3, er sieht weder Pfade noch Namen noch Musik. Er sieht aber, *dass* iPhone und Mac reden, wann, und wie viele Bytes — aus den Grössen der Dateien liesse sich mit Mühe raten, welche Alben es sind (nichts wird aufgefüllt). Das Bonjour-TXT (`v=3`, `pair=1`) ist offen. |
| **Wer sich dazwischen schaltet, nach der Kopplung** (oder mit `fp` aus dem Ordner) | Ja: ohne den privaten Schlüssel des Macs scheitert er am Handshake. Das iPhone schickt ihm nichts. |
| **… während der Kopplung** | Ja, solange hingesehen wird. Die Zahl des iPhones und die des Macs sind verschieden; ein Angreifer trifft durch Zufall mit 1 : 1 000 000 je Versuch, höchstens 3 Versuche je Fenster, und das Commitment nimmt ihm das Probieren. *Mac:* Unter seinen drei Zahlen steht die des iPhones nicht; nur wer blind tippt, trifft in 1 von 3 Fällen die des Angreifers, der dann Musik vom Mac holen kann. *iPhone:* Es fragt „hat der mac die zahl angenommen?“, und am Mac steht dann „andere zahl — abgebrochen“ oder noch die Wahl. Wer trotzdem „ja, koppeln“ tippt, koppelt das iPhone mit dem Angreifer, und der kann ihm im WLAN Dateien schicken. |
| **Ein Fremder, der sich im Kopplungsfenster beim Mac meldet** | Ja, solange am Mac hingesehen wird. Er rechnet mit dem Mac eine richtige Zahl aus, aber sie steht auf *seinem* Telefon; das eigene iPhone zeigt keine („der mac koppelt gerade ein anderes gerät“), also „keine passt“. Dazu: das Fenster öffnet man selbst, es gilt 2 Minuten, eine Kopplung zur Zeit, der Mac zeigt den Namen und warnt, wenn sich ein zweites Gerät gemeldet hat. Blind getippt trifft man seine Zahl in 1 von 3 Fällen. |
| **Ein falscher Mac, der `pair=1` ankündigt** | Ja: Sieht das iPhone zwei Macs im Kopplungsfenster, verbindet es sich mit keinem. Kommt es trotzdem an den falschen (der echte ist gerade still), zeigt der echte Mac keine Wahl und kein „angenommen“, also „nein“ am iPhone. |
| **Wer tippt, ohne hinzusehen** | Teilweise. Am Mac gibt es kein „stimmt“, man muss eine von drei Zahlen treffen: blind trifft man ohne Angreifer meist daneben (Abbruch, neu), mit Angreifer seine in 1 von 3 Fällen statt jedes Mal. Die Frage am iPhone ist ein Ja/Nein; blind „ja“ schadet aber nur, wenn gerade jemand dazwischen ist. |
| **Wer den Abgleich-Ordner lesen kann** | Nein für die Musik, ja für das iPhone: mit `K` kann er sich im selben WLAN als iPhone ausgeben und Musik vom Mac holen. Sich als Mac ausgeben kann er nicht mehr (im Ordner steht nur `fp`, nicht der Schlüssel). Gekoppelte iPhones berührt das nicht. Gegenmittel am Mac: neuer `key`. Wer im Ordner **schreiben** kann, kann seinen eigenen `fp` dazuschreiben und sich dann als Mac ausgeben — aber er kann ohnehin schon über `zum iphone` Dateien aufs iPhone legen. |
| **Ein gestohlenes, entsperrtes iPhone** | Nein: wer es hat, holt im WLAN des Macs, was dort wartet, wie man selbst. Die Schlüssel bleiben auf dem Gerät (nicht im Backup, nicht auf ein anderes Gerät übertragbar). Gegenmittel: am Mac entkoppeln, bei Weg a neuer `key`. |
| **Wer nur Lärm macht** | Nein: ein Fremder kann das Kopplungsfenster mit drei falschen Versuchen schliessen oder belegt halten. Man öffnet es neu. |

### Wortlaut

Alles klein.

**iPhone, menü → musik → im wlan**

| was | Wortlaut |
| --- | --- |
| ein Mac | `mac 9cc7 9a61 · seit 2.12.2026` (gekoppelt) / `mac 9cc7 9a61 · über den ordner` |
| Knopf | `mit einem mac koppeln` |
| Name | `name dieses iphones · iphone` |
| Tipp auf einen gekoppelten Mac, dann noch einmal | `entkoppeln` (im Ton von „an“) |

**iPhone, die Kopplung**

| Stand | Wortlaut |
| --- | --- |
| sucht | `am mac: iphone koppeln…` / `sucht den mac …` |
| mehrere | `mehr als ein mac koppelt gerade` |
| Zahl | `am mac antippen:` **425 168** · `abbrechen` |
| Frage | `hat der mac die zahl angenommen?` · `ja, koppeln` `nein` |
| fertig | `gekoppelt mit mac 9cc7 9a61` |
| Mac bricht ab | `am mac abgebrochen` |
| besetzt | `der mac koppelt gerade ein anderes gerät` |
| zu | `das fenster am mac ist zu` |
| entkoppelt | `der mac hat dieses iphone entkoppelt` |
| alt | `kessler auf dem mac ist zu alt` |
| Ordner alt | `kessler auf dem mac erneuern` |

**Mac**

| Stand | Wortlaut |
| --- | --- |
| Menü | `iphone koppeln…` |
| offen | `iphone koppeln` · `auf dem iphone: menü → musik → im wlan → mit einem mac koppeln` · `noch 1:52` · `dieser mac: 9cc7 9a61` |
| Wahl | `welche zahl zeigt „iphone“?` · **425 168** · **093 417** · **771 250** · `keine passt` |
| Warnung | `vorsicht: noch ein gerät wollte koppeln` |
| falsch | `andere zahl — abgebrochen` |
| angenommen | `angenommen — jetzt am iphone koppeln` |
| iPhone sagt nein | `am iphone abgebrochen` |
| fertig | `„iphone“ ist gekoppelt` |
| Liste | `gekoppelte iphones` · `iphone · seit 2.12.2026` · `entkoppeln` |
| zu | `fenster zu: drei versuche` / `fenster zu: zeit um` |
