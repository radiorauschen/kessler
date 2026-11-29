dmg_dressed() {
  local stage="$1" out="$2" work="$3"
  local volume="kessler $VERSION"
  local commit
  commit="$(git -C "$ROOT" rev-parse --short=7 HEAD 2>/dev/null || true)"
  rm -rf "$work" && mkdir -p "$work" || return 1
  command -v swift >/dev/null || { echo "  dmg: swift fehlt (xcode-select --install)"; return 1; }
  command -v tiffutil >/dev/null || { echo "  dmg: tiffutil fehlt"; return 1; }
  echo "  dmg: version ins bild…"
  swift "$ROOT/bundle/dmg-stamp.swift" "$ROOT/bundle/dmg/background.png" "$work/bg.png" 1 \
    "$ROOT/fonts/Asap/Asap-Variable.ttf" "$VERSION" "$commit" || { echo "  dmg: dmg-stamp.swift ging nicht"; return 1; }
  swift "$ROOT/bundle/dmg-stamp.swift" "$ROOT/bundle/dmg/background@2x.png" "$work/bg@2x.png" 2 \
    "$ROOT/fonts/Asap/Asap-Variable.ttf" "$VERSION" "$commit" || { echo "  dmg: dmg-stamp.swift ging nicht (@2x)"; return 1; }
  tiffutil -cathidpicheck "$work/bg.png" "$work/bg@2x.png" -out "$work/background.tiff" >/dev/null \
    || { echo "  dmg: tiffutil ging nicht"; return 1; }
  mkdir -p "$stage/.background" && cp "$work/background.tiff" "$stage/.background/background.tiff"
  hdiutil create -volname "$volume" -srcfolder "$stage" -ov -format UDRW "$work/rw.dmg" >/dev/null \
    || { echo "  dmg: beschreibbares image ging nicht"; return 1; }
  if [[ -d "/Volumes/$volume" ]]; then
    echo "  dmg: „$volume“ ist noch geöffnet — wird ausgeworfen…"
    hdiutil detach "/Volumes/$volume" -quiet || hdiutil detach "/Volumes/$volume" -force -quiet || true
  fi
  local mounted
  mounted="$(hdiutil attach -readwrite -noverify -noautoopen "$work/rw.dmg" | awk -F'\t' '/\/Volumes\// {print $NF; exit}')"
  [[ -n "$mounted" ]] || { echo "  dmg: image liess sich nicht einhängen"; return 1; }
  local disk="${mounted##*/}"
  echo "  dmg: der finder richtet das fenster ein…"
  # hdiutil attach kehrt zurück, sobald das volume eingehängt ist — der Finder
  # erfährt davon erst etwas später (über diskarbitration). Ist der mac gerade
  # beschäftigt (frisch signierte/notarisierte app: spotlight, gatekeeper
  # schauen hinein), kennt er die disk beim ersten befehl noch nicht und
  # antwortet -1728 („kann nicht gelesen werden“). Also warten, bis er sie
  # kennt, und das einrichten notfalls wiederholen.
  local i known=
  for i in $(seq 1 40); do
    if [[ "$(osascript -e "tell application \"Finder\" to exists disk \"$disk\"" 2>/dev/null)" == "true" ]]; then
      known=1; break
    fi
    sleep 0.5
  done
  [[ -n "$known" ]] || echo "  dmg: der finder sieht „$disk“ nach 20 s noch nicht — versuche es trotzdem"
  cat > "$work/dress.applescript" <<APPLESCRIPT
tell application "Finder"
  tell disk "$disk"
    open
    set current view of container window to icon view
    set toolbar visible of container window to false
    set statusbar visible of container window to false
    set the bounds of container window to {160, 120, 840, 848}
    set view to the icon view options of container window
    set arrangement of view to not arranged
    set icon size of view to 80
    set text size of view to 12
    set background picture of view to file ".background:background.tiff"
    set position of item "kessler.app" of container window to {410, 133}
    set position of item "Applications" of container window to {184, 220}
    close
    open
    update without registering applications
    delay 1
    close
  end tell
end tell
APPLESCRIPT
  local dressed=1 err= try
  for try in 1 2 3; do
    err="$(osascript "$work/dress.applescript" 2>&1 >/dev/null)" && { dressed=0; break; }
    [[ -n "$err" ]] && echo "$err"
    # -1743: keine erlaubnis — da hilft kein neuer versuch.
    grep -q -e '-1743' <<<"$err" && break
    [[ $try -lt 3 ]] && { echo "  dmg: der finder hat nicht mitgemacht — neuer versuch ($((try + 1))/3)…"; sleep 3; }
  done
  # Der Finder schreibt .DS_Store (die fenstereinstellung mit dem bild) erst
  # verzögert: kurz warten, bis sie auf der disk ist, sonst geht die dmg ohne bild auf.
  if [[ $dressed -eq 0 ]]; then
    for i in $(seq 1 20); do [[ -f "$mounted/.DS_Store" ]] && break; sleep 0.5; done
    [[ -f "$mounted/.DS_Store" ]] || { echo "  dmg: der finder hat keine .DS_Store geschrieben"; dressed=1; }
  fi
  sync
  hdiutil detach "$mounted" -quiet || hdiutil detach "$mounted" -force -quiet
  if [[ $dressed -ne 0 ]]; then
    if grep -q -e '-1743' <<<"$err"; then
      echo "  dmg: der finder liess sich nicht steuern (systemeinstellungen → datenschutz → automation: terminal → finder erlauben)"
    else
      echo "  dmg: der finder hat das fenster nicht eingerichtet (keine frage der erlaubnis — siehe die meldung darüber)"
    fi
    return 1
  fi
  rm -f "$out"
  hdiutil convert "$work/rw.dmg" -format UDZO -o "$out" >/dev/null || return 1
  rm -rf "$work"
}
