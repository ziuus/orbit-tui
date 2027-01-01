#!/usr/bin/env bash
# Non-interactive driver for a real PTY (Linux CI). No host user state or network.
set -euo pipefail
binary=$1
fixture=$2
export HOME="$fixture/home"
export XDG_CONFIG_HOME="$HOME/.config"
export XDG_DATA_HOME="$HOME/.local/share"
export XDG_CACHE_HOME="$HOME/.cache"
export XDG_STATE_HOME="$HOME/.local/state"
export XDG_RUNTIME_DIR="$fixture/runtime"
mkdir -m 700 -p "$HOME" "$XDG_RUNTIME_DIR"
cd "$HOME"
socket="$fixture/tmux.sock"
mux=(tmux -S "$socket" -f "$fixture/tmux.conf")
printf 'set -g status off\nset -g default-terminal xterm-256color\nset -g history-limit 0\n' > "$fixture/tmux.conf"
trap '"${mux[@]}" kill-server 2>/dev/null || true' EXIT
[[ $(id -u) -ne 0 ]]
[[ ! -e "$HOME/.config/orbit/config.toml" ]]
# Assert isolated net namespace: no physical interface/default route.
[[ $(ip -o link show | cut -d: -f2 | xargs) == lo ]]
echo "Non-root synthetic HOME and offline network namespace verified."
"$binary" --version
cat > "$fixture/run.sh" <<'SH'
#!/usr/bin/env bash
before=$(stty -g)
binary=$1; fixture=$2; shift 2
"$binary" "$@"
status=$?
after=$(stty -g)
printf '%s\n' "$status" > "$fixture/exit-status"
if [[ "$before" == "$after" ]]; then
  echo restored > "$fixture/tty-state"
else
  echo changed > "$fixture/tty-state"
fi
sleep 60
SH
start() {
  rm -f "$fixture/exit-status" "$fixture/tty-state"
  local width=$1 height=$2; shift 2
  local command
  printf -v command "%q " bash "$fixture/run.sh" "$binary" "$fixture" "$@"
  "${mux[@]}" new-session -d -s smoke -x "$width" -y "$height" "$command"
  [[ $("${mux[@]}" display-message -p -t smoke '#{pane_width}x#{pane_height}') == "${width}x${height}" ]]
}
key() { "${mux[@]}" send-keys -t smoke "$@"; }
screen() { "${mux[@]}" capture-pane -p -t smoke; }
wait_screen() {
  local expected=$1
  for i in {1..50}; do
    if screen | grep -F -- "$expected" >/dev/null; then
      printf 'PASS visible: %s\n' "$expected"
      return
    fi
    [[ ! -f "$fixture/exit-status" ]] || break
    sleep .2
  done
  echo "FAIL expected on terminal: $expected" >&2
  exit 1
}
wait_absent() {
  local expected=$1
  for i in {1..50}; do
    if ! screen | grep -F -- "$expected" >/dev/null; then
      printf 'PASS disappeared: %s\n' "$expected"
      return
    fi
    sleep .2
  done
  echo "FAIL still on terminal: $expected" >&2
  exit 1
}
wait_file() {
  local expected=$1 file=$2
  for i in {1..50}; do
    if [[ -f "$file" ]] && grep -Fx -- "$expected" "$file" >/dev/null; then
      printf 'PASS persistence: %s\n' "$expected"
      return
    fi
    sleep .2
  done
  echo "FAIL expected in synthetic file: $expected" >&2
  exit 1
}
quit() {
  key "${1:-q}"
  wait_file 0 "$fixture/exit-status"
  wait_file restored "$fixture/tty-state"
  "${mux[@]}" kill-session -t smoke
}
config="$XDG_CONFIG_HOME/orbit/config.toml"
todo="$XDG_CONFIG_HOME/orbit/todo.md"
start 80 24
wait_screen 'Welcome to Orbit!'
quit
[[ ! -f "$config" ]]
echo 'PASS quit from first setup without writing configuration.'
start 80 24
wait_screen 'Welcome to Orbit!'
quit C-c
[[ ! -f "$config" ]]
echo 'PASS Ctrl-C from first setup restores terminal without writing configuration.'
start 80 24
wait_screen 'Welcome to Orbit!'
key Enter
wait_screen 'Dependencies (Audio Visualizer)'
key Enter
wait_screen 'Graphics Engine'
key 2 Enter
wait_screen 'Setup Complete!'
key Enter
wait_absent 'Orbit First-Time Setup'
wait_screen 'top processes'
wait_screen 'RAM'
wait_absent 'terminal too small'
wait_file 'pixel_images = false' "$config"
key '?'
wait_screen 'orbit · help'
key Escape
wait_absent 'orbit · help'
key 2
wait_screen 'processes'
wait_screen 'cpu%'
wait_absent 'terminal too small'
key 1
wait_screen 'top processes'
quit
echo 'PASS 80x24: setup, live dashboard/monitor, help, clean exit and terminal restoration.'
start 80 24 setup
wait_screen 'Welcome to Orbit!'
key Enter
wait_screen 'Dependencies (Audio Visualizer)'
key Enter
wait_screen 'Graphics Engine'
wait_screen 'High-Res Engine (Requires Kitty/Sixel support) (Selected)'
key Escape
wait_absent 'Orbit First-Time Setup'
wait_file 'pixel_images = false' "$config"
key I
wait_file 'pixel_images = true' "$config"
quit
echo 'PASS graphics preference survives launch; Esc dismisses setup; I changes saved preference.'
start 120 36
wait_screen 'top processes'
wait_absent 'Orbit First-Time Setup'
wait_file 'pixel_images = true' "$config"
key 4
wait_screen 'focus timer'
wait_screen 'tasks'
wait_file 'startup_mode = "workspace"' "$config"
seed_count=$(grep -Ec '^-[[:space:]]\[[ xX]\]' "$todo" || true)
key Tab Tab Tab
key a
wait_screen 'Enter submit'
"${mux[@]}" send-keys -t smoke -l 'orbit smoke fixture'
wait_screen 'orbit smoke fixture'
key Enter
wait_file '- [ ] orbit smoke fixture' "$todo"
key Escape
for ((i=0;i<seed_count;i++)); do key Down; done
wait_screen 'orbit smoke fixture'
key Space
wait_file '- [x] orbit smoke fixture' "$todo"
quit
start 120 36
wait_screen 'focus timer'
wait_screen 'tasks'
wait_absent 'Orbit First-Time Setup'
wait_file '- [x] orbit smoke fixture' "$todo"
key Tab Tab Tab
for ((i=0;i<seed_count;i++)); do key Down; done
wait_screen 'orbit smoke fixture'
key d
for i in {1..50}; do
  if ! grep -F 'orbit smoke fixture' "$todo" >/dev/null; then break; fi
  sleep .2
done
! grep -F 'orbit smoke fixture' "$todo" >/dev/null
wait_absent 'orbit smoke fixture'
quit
echo 'PASS 120x36: workspace navigation, add/toggle task, relaunch persistence, delete fixture and terminal restoration.'

start 79 23
wait_screen 'focus timer'
key 1
wait_screen 'terminal too small — need 80×24, have 79×23'
quit
echo 'PASS honest physical minimum message for smaller terminals.'
