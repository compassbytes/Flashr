# Schermweergave in Flashr-stijl (licht): eigen kleurenpalet op de Linux-console.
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
}
at() { printf "${E}[%d;%dH" "$1" "$2"; }
c_ink="${E}[0;37;40m"; c_blue="${E}[0;34;40m"; c_bblue="${E}[1;34;40m"; c_grey="${E}[1;30;40m"
c_green="${E}[0;32;40m"; c_red="${E}[0;31;40m"; c_amber="${E}[0;33;40m"
header() {
  printf "${E}[2J"; at 2 4; printf "${c_bblue}Flashr${c_ink}  Network server"
  at 2 $((COLS-20)); printf "${c_grey}by Compassbytes${c_ink}"
}
ui_step() { header; at 6 4; printf "${c_bblue}%s${c_ink}" "$1"; at 8 4; printf "%s${E}[K" "$2"; echo "$(date +%T) $1: $2" >> /run/flashr.log; }
ui_fail() {
  header; at 6 4; printf "${c_red}%s${c_ink}" "$1"; at 8 4; printf "%s" "$2"
  at 11 4; printf "${c_grey}Press any key to shut down.${c_ink}"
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
ui_draw() {
  n=$(clients_count)
  at 5 4; printf "${c_green}● Server running${c_ink}${E}[K"
  at 5 24; if [ "$MODE" = proxy ]; then printf "${c_grey}Shares the network with your router${c_ink}${E}[K"; else printf "${c_grey}Direct cable - Flashr hands out addresses${c_ink}${E}[K"; fi
  printf "$c_blue"; bigtext 7 4 "$IP"; printf "$c_ink"
  at 13 4; printf "${c_grey}On the other PC: start from the network (often F12) and choose Flashr.${c_ink}${E}[K"
  at 15 4; printf "${c_bblue}%s${c_ink} PC%s connected   ${c_grey}%s system%s available${c_ink}${E}[K" "$n" "$([ "$n" = 1 ] || echo s)" "$ITEMS" "$([ "$ITEMS" = 1 ] || echo s)"
  row=17; clients_list | head -n $((ROWS-21)) | while IFS='|' read ip what; do
    at $row 6; printf "%-16s ${c_grey}%s${c_ink}${E}[K" "$ip" "$what"; row=$((row+1)); done
  r=$(( 17 + $(clients_list | head -n $((ROWS-21)) | wc -l) )); while [ $r -lt $((ROWS-3)) ]; do at $r 1; printf "${E}[K"; r=$((r+1)); done
  at $((ROWS-2)) 4; printf "${E}[7;34m  S  Stop  ${c_ink}  ${c_grey}Stops the server and shuts down this PC${c_ink}${E}[K"
}
ui_loop() {
  header
  while :; do
    ui_draw
    if read -t 2 -n 1 -s k; then
      case "$k" in
        s|S) at $((ROWS-2)) 4; printf "${c_red}Stop the server? Press S again to shut down, any other key to go back.${c_ink}${E}[K"
             read -n 1 -s k2; case "$k2" in s|S) stop_all; header; at 6 4; printf "Shutting down..."; sync; poweroff -f;; esac
             header;;
        d|D) clear_screen_log;;
      esac
    fi
  done
}
clear_screen_log() { header; at 4 1; { tail -n 8 /run/flashr.log; tail -n 6 /run/httpd.log; tail -n 6 /run/dnsmasq.log; } | cut -c1-$((COLS-2)); read -n 1 -s _; header; }
