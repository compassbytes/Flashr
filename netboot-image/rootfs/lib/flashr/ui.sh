# Schermweergave. Normaal tekent flashr-screen (screen.rs) het scherm in het thema van de stick, maten voor 1920x1080.
# Lukt dat niet op een pc, dan dezelfde teksten op de gewone console met een eigen kleurenpalet.
SF=/lib/flashr/screen/font.bin
# $1 = plaatje of -, opdrachten van stdin. Mislukt het één keer, dan verder met de console.
gfx() {
  [ "$GFX" = 1 ] || return 1
  flashr-screen "$1" $SF 2>/dev/null && return 0
  GFX=0; flashr-screen off; printf "${E}[2J"; return 1
}
# Als de stick gevonden is: plaatje, kleuren en versie uit het thema
gfx_theme() {
  T=/stick/ventoy/theme/flashr; BG=/run/server.png; PILL=$T/pill.png
  if [ -f $T/netboot/server.png ] && cp $T/netboot/server.png $BG; then cp $PILL /run/pill.png; else cp /lib/flashr/screen/server.png $BG; T=/none; cp /lib/flashr/grub/pill.png /run/; fi
  col() { c=$(sed -n "s/.*$1\"\{0,1\}#\([0-9A-Fa-f]\{6\}\).*/\1/p" $T/theme.txt 2>/dev/null | head -n 1); echo ${c:-$2}; }
  INK=$(col ' item_color = ' 0A1020); MUTE=$(col 'HOTKEY_TIP@" color = ' 566176); ACC=$(col 'Boot in %d s" color = ' 0B63E5)
  ROW=$(col 'text screen: .*track ' E8EDF4); CHIP=$(col 'text = "[Flashr v]*[0-9][0-9.]*" color = ' 116A45)
  FV=$(sed -n 's/.*text = "\([Flashr v]*[0-9][0-9.]*\)" color.*/\1/p' $T/theme.txt 2>/dev/null | head -n 1)
}
frame() { # vaste delen: versie van Flashr, uitleg onderin en het blauwe label
  echo "T 1593 89 x 0 $CHIP 200 ${FV:-Flashr}"
  echo "T 547 950 x 1 $MUTE 1000 $1"
  echo "P 1572 946 /run/pill.png"; echo "T 1622 954 x 2 FFFFFF 176 FlashrNet v$(cat /lib/flashr/version)"
}
say() { # $1 kop, $2 uitleg, $3 kleur van de kop, $4 regel onderin
  if [ -z "$BG" ]; then { echo "T 960 476 c 4 FFFFFF 1700 $1"; echo "T 960 548 c 1 9AA3B2 1700 $2"; } | gfx -
  else { frame "$4"; echo "T 552 290 x 4 ${3:-$INK} 1240 $1"; echo "T 552 362 x 1 $MUTE 1240 $2"; } | gfx $BG; fi
}
E=$(printf '\033')
B="█"
ui_init() {
  printf '\033%%G'                                  # UTF-8
  w=$(cut -d, -f1 /sys/class/graphics/fb0/virtual_size 2>/dev/null)
  if [ "${w:-0}" -ge 1600 ]; then loadfont < /lib/flashr/font32.psf 2>/dev/null
  elif [ "${w:-0}" -ge 1000 ]; then loadfont < /lib/flashr/font24.psf 2>/dev/null; fi
  # palet: 0 achtergrond, 7 tekst (inkt), 4 blauw, 6 cyaan, 2 groen, 1 rood, 3 oranje, 8 grijs, 15 wit
  printf "${E}]P0F4F6FA${E}]P70B1020${E}]P40B63E5${E}]P61FB6F0${E}]P21E9E5A${E}]P1D64545${E}]P3C98A00${E}]P87A8499${E}]PFFFFFFF${E}]PC0B63E5"
  printf "${E}[0;37;40m${E}[2J${E}[H${E}[?25l"
  setterm -blank 0 2>/dev/null; printf "${E}[9;0]"   # scherm niet laten uitgaan
  COLS=$(stty size 2>/dev/null | cut -d' ' -f2); ROWS=$(stty size 2>/dev/null | cut -d' ' -f1)
  [ -n "$COLS" ] || COLS=80; [ -n "$ROWS" ] || ROWS=25
  GFX=1; BG=; flashr-screen on 2>/dev/null || GFX=0
}
at() { printf "${E}[%d;%dH" "$1" "$2"; }
c_ink="${E}[0;37;40m"; c_blue="${E}[0;34;40m"; c_bblue="${E}[1;34;40m"; c_grey="${E}[1;30;40m"
c_green="${E}[0;32;40m"; c_red="${E}[0;31;40m"; c_amber="${E}[0;33;40m"
header() {
  printf "${E}[2J"; at 2 4; printf "${c_bblue}FlashrNet${c_ink} server v$(cat /lib/flashr/version)"
  at 2 $((COLS-20)); printf "${c_grey}by Compassbytes${c_ink}"
}
ui_step() { say "$1" "$2" || { header; at 6 4; printf "${c_bblue}%s${c_ink}" "$1"; at 8 4; printf "%s${E}[K" "$2"; }; echo "$(date +%T) $1: $2" >> /run/flashr.log; }
ui_fail() {
  say "$1" "$2 Press any key to shut down." D64545 || {
    header; at 6 4; printf "${c_red}%s${c_ink}" "$1"; at 8 4; printf "%s" "$2"
    at 11 4; printf "${c_grey}Press any key to shut down.${c_ink}"
  }
  read -n 1 -s _; poweroff -f
}
# Grote cijfers (5 regels hoog) voor het IP-adres
glyph() {
  case "$1" in
    0) set -- "████" "█  █" "█  █" "█  █" "████";; 1) set -- "  █ " " ██ " "  █ " "  █ " " ███";;
    2) set -- "████" "   █" "████" "█   " "████";; 3) set -- "████" "   █" " ███" "   █" "████";;
    4) set -- "█  █" "█  █" "████" "   █" "   █";; 5) set -- "████" "█   " "████" "   █" "████";;
    6) set -- "████" "█   " "████" "█  █" "████";; 7) set -- "████" "   █" "  █ " " █  " " █  ";;
    8) set -- "████" "█  █" "████" "█  █" "████";; 9) set -- "████" "█  █" "████" "   █" "████";;
    .) set -- "  " "  " "  " "  " "██";; *) set -- " " " " " " " " " ";;
  esac
  G1=$1; G2=$2; G3=$3; G4=$4; G5=$5
}
bigtext() { # $1 rij, $2 kolom, $3 tekst
  r1=""; r2=""; r3=""; r4=""; r5=""; s=$3
  while [ -n "$s" ]; do c=${s%"${s#?}"}; s=${s#?}; glyph "$c"
    r1="$r1$G1 "; r2="$r2$G2 "; r3="$r3$G3 "; r4="$r4$G4 "; r5="$r5$G5 "; done
  for i in 1 2 3 4 5; do at $(($1+i-1)) $2; eval "printf '%s' \"\$r$i\""; done
}
# Hoofdscherm: groot IP, verbonden pc's, één Stoppen-knop
HELP="On the other PC: start from the network (PXE) and choose FlashrNet."
if_proxy() { if [ "$MODE" = proxy ]; then echo "Shares the network with your router"; else echo "Direct cable - Flashr hands out addresses"; fi; }
pcs() { echo "$1 PC$([ "$1" = 1 ] || echo s) connected"; }
systems() { echo "$ITEMS system$([ "$ITEMS" = 1 ] || echo s) available"; }
ui_gfx() { # opdrachten voor het hoofdscherm; de laatste vijf pc's passen
  frame "$HELP"
  echo "R 554 289 16 16 8 1E9E5A"; echo "T 584 278 x 3 $INK 300 Server running"; echo "T 812 280 x 1 $MUTE 700 $(if_proxy)"
  echo "T 546 334 x 5 $ACC 1250 $IP"
  echo "T 552 510 x 3 $INK 500 $(pcs $(clients_count))"; echo "T 812 512 x 1 $MUTE 500 $(systems)"
  y=566; clients_list | tail -n 5 | while IFS='|' read ip what; do
    echo "R 552 $y 1248 52 16 $ROW"; echo "T 576 $((y+11)) x 2 $INK 260 $ip"; echo "T 850 $((y+9)) x 1 $MUTE 920 $what"; y=$((y+60)); done
}
ui_draw() {
  if [ "$GFX" = 1 ]; then
    ui_gfx > /run/ui.new
    [ -z "$NEW" ] && cmp -s /run/ui.new /run/ui.old && return
    NEW=; mv /run/ui.new /run/ui.old; gfx $BG < /run/ui.old && return
    header
  fi
  n=$(clients_count)
  at 5 4; printf "${c_green}● Server running${c_ink}${E}[K"
  at 5 24; printf "${c_grey}$(if_proxy)${c_ink}${E}[K"
  printf "$c_blue"; bigtext 7 4 "$IP"; printf "$c_ink"
  at 13 4; printf "${c_grey}$HELP${c_ink}${E}[K"
  at 15 4; printf "${c_bblue}$(pcs $n)${c_ink}   ${c_grey}$(systems)${c_ink}${E}[K"
  row=17; clients_list | head -n $((ROWS-21)) | while IFS='|' read ip what; do
    at $row 6; printf "%-16s ${c_grey}%s${c_ink}${E}[K" "$ip" "$what"; row=$((row+1)); done
  r=$(( 17 + $(clients_list | head -n $((ROWS-21)) | wc -l) )); while [ $r -lt $((ROWS-3)) ]; do at $r 1; printf "${E}[K"; r=$((r+1)); done
  at $((ROWS-2)) 4; printf "${E}[7;34m  S  Stop  ${c_ink}  ${c_grey}Stops the server and shuts down this PC${c_ink}${E}[K"
}
ui_loop() {
  [ "$GFX" = 1 ] || header
  NEW=1
  while :; do
    ui_draw
    if read -t 2 -n 1 -s k; then
      case "$k" in
        s|S) say "Stop the server?" "Press S again to shut down this PC, any other key to go back." D64545 || { at $((ROWS-2)) 4; printf "${c_red}Stop the server? Press S again to shut down, any other key to go back.${c_ink}${E}[K"; }
             read -n 1 -s k2; case "$k2" in s|S) stop_all; say "Shutting down..." "" || { header; at 6 4; printf "Shutting down..."; }; sync; poweroff -f;; esac;;
        d|D) screen_log;;
        *) continue;;
      esac
      NEW=1; [ "$GFX" = 1 ] || header
    fi
  done
}
last_log() { tail -n 8 /run/flashr.log; tail -n 6 /run/httpd.log; tail -n 6 /run/dnsmasq.log; }
screen_log() {
  { frame "Press any key to go back."; y=282; last_log 2>/dev/null | tr -d '\r' | while IFS= read -r l; do echo "T 552 $y x 0 $INK 1250 $l"; y=$((y+28)); done; } | gfx $BG ||
    { header; at 4 1; last_log | cut -c1-$((COLS-2)); }
  read -n 1 -s _
}
