# Drives a test build of Shelf from a script. Read README.md next to this file first.
#   S=<scratch folder that holds shelf-dev>; . drive-app.sh; start run1; say show 3; val "$CARDS"; stop
start() { local d="$S/$1"; mkdir -p "$d/data"; : > "$d/in"; : > "$d/out"; rm -f "$d/seen"
    ( tail -n +1 -f "$d/in" | SHELF_DATA_DIR="$d/data" "$S/shelf-dev" > "$d/out" 2>&1 ) &
    echo "$1" > "$S/current"; sleep 2; }
say() { local d="$S/$(cat "$S/current")"; printf '%s\n' "$1" >> "$d/in"; sleep "${2:-0.6}"; }
out() { local d="$S/$(cat "$S/current")"; local seen=0; [ -f "$d/seen" ] && seen=$(cat "$d/seen")
    local total; total=$(wc -l < "$d/out" | tr -d ' '); tail -n +"$((seen + 1))" "$d/out"; echo "$total" > "$d/seen"; }
js() { say "eval Promise.resolve().then(() => ($1)).then((v) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {event: 'dev-log', payload: v}), (e) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {event: 'dev-log', payload: 'ERROR ' + e}))" "${2:-0.8}"; }
sjs() { say "eval-settings Promise.resolve().then(() => ($1)).then((v) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {event: 'dev-log', payload: v}), (e) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {event: 'dev-log', payload: 'ERROR ' + e}))" "${2:-0.8}"; }
val() { js "$1" "${2:-0.8}"; out | grep dev-log | tail -1; }
sval() { sjs "$1" "${2:-0.8}"; out | grep dev-log | tail -1; }
stop() { say quit 1; pkill -f "tail -n [+]1 -f $S/" 2>/dev/null; true; }
# The cards of the Sift view: name, meta, asking, and each folder button with * tinted, ~ sparkle.
CARDS="[...document.querySelectorAll('.sift_front .sift_list > li')].map(li => li.querySelector('.sift_card') ? li.querySelector('.sift_name').textContent + (li.querySelector('.sift_asking') ? ' (asking)' : '') + ' {' + [...li.querySelectorAll('.sift_chips .sift_chip')].map(c => (c.querySelector('.sift_spark') ? '~' : '') + c.textContent + (c.classList.contains('sift_chip--named') ? '*' : '')).join(', ') + '}' : 'LINE ' + li.textContent)"
