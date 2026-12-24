# Grafisch menu (GRUB-tegelmenu, zelfde als de app) in de stijl van de stick.
# Lukt het niet op een pc, dan eerst een veilige schermstand en daarna het tekstmenu (cgi-bin/first).
GT=/stick/ventoy/theme/flashr
gq() { echo "$1" | tr -d '"\\$`{}'"'"; }
class_of() { # icoon uit menu_class van ventoy.json: langste sleutel die in de bestandsnaam staat
  b=${1##*/}
  c=$(tr -d '\n' < /stick/ventoy/ventoy.json 2>/dev/null | grep -o '{[^{}]*"class"[^{}]*}' | awk -v b="$b" '
    { k=""; c=""; if (match($0, /"key": *"[^"]*"/)) { k=substr($0, RSTART, RLENGTH); sub(/^"key": *"/, "", k); sub(/"$/, "", k) }
      if (match($0, /"class": *"[^"]*"/)) { c=substr($0, RSTART, RLENGTH); sub(/^"class": *"/, "", c); sub(/"$/, "", c) }
      if (k != "" && index(b, k) && length(k) > best) { best=length(k); out=c } }
    END { print out }')
  [ -n "$c" ] && [ -f $GT/icons/$c.png ] && { echo "$c"; return; }
  case "$1" in /Windows/*) echo win11;; *) echo flashr-own;; esac
}
write_grub() {
  [ -f $GT/theme.txt ] || { echo "gfx: no theme on the stick, text menu only" >> /run/flashr.log; return 0; }
  W=/srv/www/grub; mkdir -p $W/theme/nb /srv/tftp/grub
  for f in $GT/*; do b=${f##*/}; case $b in theme.txt) ;; *) ln -sf $f $W/theme/$b;; esac; done
  st=$(sed -n 's/.*"style": *"\([a-z]*\)".*/\1/p' /stick/flashr.json 2>/dev/null | head -n 1)
  case "$st" in dark|navy) st=dark;; *) st=light;; esac
  cp /lib/flashr/grub/*.pf2 $W/theme/nb/
  [ -f $GT/netpill.png ] || cp /lib/flashr/grub/netpill*.png $W/theme/ # ouder thema op de stick
  cp /lib/flashr/grub/core.0 $W/core.0; cp /lib/flashr/grub/ipxe.lkrn /srv/www/ipxe.lkrn
  sed -e 's/@VTOY_HOTKEY_TIP@/Arrows: choose   Enter: start   Esc: back/' -e 's/@VTOY_MEM_DISK@//' \
      -e 's/left = 82% top = 88%+1/left = 82% top = 16%+4/' $GT/theme.txt > $W/theme/theme.txt
  # Kleuren uit het thema van de stick, zodat ook een skin klopt. Rechtsonder staat het adres van de server.
  mc=$(sed -n 's/.*@VTOY_HOTKEY_TIP@" color = "#\([0-9A-Fa-f]*\)".*/\1/p' $GT/theme.txt | head -n 1); [ -n "$mc" ] || case $st in dark) mc=A5ABB5;; *) mc=566176;; esac
  ic=$(sed -n 's/^ *item_color = "#\([0-9A-Fa-f]*\)".*/\1/p' $GT/theme.txt | head -n 1)
  echo "+ label { left = 28%+17 top = 16% width = 50% height = 30 text = \"Everything on this stick, over the network.\" color = \"#$mc\" font = \"Inter Regular 24\" align = \"left\" }" >> $W/theme/theme.txt
  sed -e 's/Inter Regular 24/Inter Regular 16/g' -e 's/Inter SemiBold Regular 24/Inter SemiBold Regular 16/g' -e 's/Inter Regular 18/Inter Regular 13/g' \
      -e 's/item_height = 74/item_height = 44/' -e 's/item_spacing = 10/item_spacing = 6/' \
      -e 's/icon_width = 52/icon_width = 30/' -e 's/icon_height = 52/icon_height = 30/' -e 's/item_icon_space = 22/item_icon_space = 12/' \
      -e 's/height = 34/height = 22/' $W/theme/theme.txt > $W/theme/safe.txt
  echo "${ic:-$mc}" > /run/gfx-ink
  {
    echo 'set srv=@SRV@'; echo 'export srv'; echo 'set root=http,$srv'
    echo 'insmod all_video'; echo 'insmod gfxterm'; echo 'insmod png'
    for f in $GT/*.pf2; do echo "loadfont (http,\$srv)/grub/theme/${f##*/}"; done
    echo 'source (http,$srv)/cgi-bin/gfx'
    echo 'set timeout=-1'
    for fo in Windows Linux Server Tools Own Other; do
      c=$(grep -c "^$fo|" /run/items); [ "$c" -gt 0 ] || continue
      case $fo in Windows) fc=folder-windows;; Linux) fc=folder-linux;; Server) fc=folder-server;; Tools) fc=folder-tools;; *) fc=folder-own;; esac
      echo "submenu \"$(folder_title $fo)  ($c)\" --class $fc {"
      grep "^$fo|" /run/items | while IFS='|' read -r _ name kind n k i a; do
        case $kind in
          linux|windows) l="$(gq "$name")   ($(need_of $n $kind "$a"))" ;;
          try) l="$(gq "$name")  (may not work over the network)" ;;
          xyz) l="$(gq "$name")  (needs internet)" ;;
          single) l="$(gq "$name")" ;;
          *) l="$(gq "$name")  (whole ISO, older PCs)" ;;
        esac
        rel=$(sed -n "s#^iso $n [a-z]* ##p" /run/flashr.log | head -n 1)
        printf '  menuentry "%s" --class %s {\n    cat (http,$srv)/cgi-bin/pick/%s\n    if [ "$grub_platform" = "efi" ]; then exit; fi\n    linux16 (http,$srv)/ipxe.lkrn\n    boot\n  }\n' "$l" "$(class_of "$rel")" $n
      done
      echo "}"
    done
    echo 'menuentry "Start this PC from its own disk" --class vtoyret { if [ "$grub_platform" = "efi" ]; then cat (http,$srv)/cgi-bin/pick/local; fi; exit }'
    echo 'menuentry "Restart this PC" --class vtoyret { reboot }'
  } > $W/menu.cfg
  # UEFI: hetzelfde menu, maar alles uit de memdisk en de keuze via een EFI-variabele naar iPXE
  sed -n '/^submenu /,$p' $W/menu.cfg | sed -e 's#cat (http,$srv)/cgi-bin/pick/\([0-9]*\)$#flashrpick \1; exit#' \
    -e '/grub_platform" = "efi" \]; then exit; fi$/d' -e '/linux16 (http/d' -e '/^    boot$/d' \
    -e 's/{ if \[ "$grub_platform.*; exit }/{ flashrpick local; exit }/' -e 's/{ reboot }/{ flashrpick restart; exit }/' > /run/menu-efi.body
  echo "gfx: graphical menu ready ($st)" >> /run/flashr.log
}
# Rechtsonder: "Netboot" met versie op netpill.png (vlak met icoon) en het adres ernaast, zelfde als net_badge in netd.rs.
# $1-$3 = breedte van een 1, een punt en een ander cijfer; $4 $5 = plaatje, $6 = tussenruimte, $7 = letter, $8 = top, $9 = hoogte, $10 = bestand, $11 = plek na het icoon
net_badge() {
  o=$(echo "$IP" | tr -cd 1 | wc -c); p=$(echo "$IP" | tr -cd . | wc -c); a=$(printf %s "$IP" | wc -c)
  t=$((o * $1 + p * $2 + (a - o - p) * $3))
  # GRUB tekent van achter naar voren, dus de tekst staat vóór het vlak
  echo "+ label { left = 94%-$((t + $6 + $4 - ${11})) top = 87%+9 width = $(($4 - ${11})) height = $9 text = \"Netboot v$(cat /lib/flashr/version)\" color = \"#FFFFFF\" font = \"Inter SemiBold Regular $7\" align = \"left\" }"
  echo "+ image { left = 94%-$((t + $6 + $4)) top = 87%+$8 width = $4 height = $5 file = \"${10}\" }"
  echo "+ label { left = 94%-$t top = 87%+9 width = $((t + 4)) height = $9 text = \"$IP\" color = \"#$(cat /run/gfx-ink)\" font = \"Inter SemiBold Regular $7\" align = \"left\" }"
}
# Bij het starten van de diensten: serveradres invullen (ook in GRUB zelf, vaste plek van 24 tekens)
gfx_start() {
  echo "S=$IP" > /run/srv
  [ -f /srv/www/grub/menu.cfg ] || return 0
  sed -i "s/@SRV@/$IP/g" /srv/www/grub/menu.cfg
  net_badge 10 8 16 212 40 14 24 4 34 netpill.png 50 >> /srv/www/grub/theme/theme.txt
  net_badge 7 5 11 148 28 10 16 5 22 netpill-small.png 36 >> /srv/www/grub/theme/safe.txt
  cp /srv/www/grub/menu.cfg /srv/tftp/grub/menu.cfg
  efi_menu theme.txt /run/menu.efi; efi_menu safe.txt /run/menu-safe.efi
}
# Zet het hele menu als tar in de memdisk van GRUB. GRUB hoeft het netwerk dan niet over te nemen van iPXE;
# daar liep het op echte laptops vast. $1 = thema, $2 = uitvoer
efi_menu() {
  W=/srv/www/grub; d=/run/gm; G=/lib/flashr/grub; rm -rf $d; mkdir -p $d/theme/icons $d/theme/nb
  for f in $W/theme/*; do case ${f##*/} in *.txt|icons|nb) ;; *) [ -f $f ] && cp -L $f $d/theme/;; esac; done
  cp $W/theme/$1 $d/theme/theme.txt
  for c in $(grep -o -e '--class [^ ]*' /run/menu-efi.body | cut -d' ' -f2 | sort -u); do cp -L $W/theme/icons/$c.png $d/theme/icons/ 2>/dev/null; done
  {
    echo 'set root=memdisk'; echo 'insmod all_video'; echo 'insmod gfxterm'; echo 'insmod png'
    for f in $d/theme/*.pf2; do echo "loadfont (memdisk)/theme/${f##*/}"; done
    if [ $1 = safe.txt ]; then
      cp $W/theme/nb/*.pf2 $d/theme/nb/; for f in $d/theme/nb/*.pf2; do echo "loadfont (memdisk)/theme/nb/${f##*/}"; done
      echo 'set gfxmode=1024x768,800x600,auto'
    else echo 'set gfxmode=1920x1080,1600x900,1366x768,1280x1024,1280x800,1024x768,auto'; fi
    echo 'terminal_output gfxterm'; echo 'set theme=(memdisk)/theme/theme.txt'; echo 'export theme'; echo 'set timeout=-1'
    cat /run/menu-efi.body
  } > $d/menu.cfg
  tar -C $d -cf /run/gm.tar menu.cfg theme; s=$(stat -c %s /run/gm.tar); O=$(cat $G/roomoff)
  # 4 MB plek; past het niet, dan krijgt de pc het tekstmenu
  if [ $s -lt 4193280 ]; then { head -c $O $G/grubmenu.efi; cat /run/gm.tar; tail -c +$((O + s + 1)) $G/grubmenu.efi; } > $2
  else echo "gfx: menu too large for GRUB ($s bytes)" >> /run/flashr.log; rm -f $2; fi
  rm -rf $d /run/gm.tar
}
