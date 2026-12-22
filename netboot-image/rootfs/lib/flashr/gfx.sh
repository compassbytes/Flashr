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
  for f in $GT/*; do b=${f##*/}; case $b in theme.txt|background.png) ;; *) ln -sf $f $W/theme/$b;; esac; done
  st=$(sed -n 's/.*"style": *"\([a-z]*\)".*/\1/p' /stick/flashr.json 2>/dev/null | head -n 1)
  case "$st" in dark|navy) ;; *) st=light;; esac
  cp /lib/flashr/grub/bg-$st.png $W/theme/background.png; cp /lib/flashr/grub/*.pf2 $W/theme/nb/
  cp /lib/flashr/grub/core.0 $W/core.0; cp /lib/flashr/grub/ipxe.lkrn /srv/www/ipxe.lkrn
  sed -e 's/@VTOY_HOTKEY_TIP@/Arrows: choose   Enter: start   Esc: back/' -e 's/@VTOY_MEM_DISK@//' -e 's/left = 87%+3/left = 80%+6/' \
      -e 's/width = 134/width = 256/' -e 's/text = "Flashr [^"]*"/text = "Flashr stick  @SRV@"/' $GT/theme.txt > $W/theme/theme.txt
  case $st in dark) mc=A5ABB5;; navy) mc=A9BBD8;; *) mc=566176;; esac
  echo "+ label { left = 28%+17 top = 16% width = 50% height = 30 text = \"Everything on this stick, over the network.\" color = \"#$mc\" font = \"Inter Regular 24\" align = \"left\" }" >> $W/theme/theme.txt
  sed -e 's/Inter Regular 24/Inter Regular 16/g' -e 's/Inter SemiBold Regular 24/Inter SemiBold Regular 16/g' -e 's/Inter Regular 18/Inter Regular 13/g' \
      -e 's/item_height = 74/item_height = 44/' -e 's/item_padding = 14/item_padding = 8/' -e 's/item_spacing = 10/item_spacing = 6/' \
      -e 's/icon_width = 52/icon_width = 30/' -e 's/icon_height = 52/icon_height = 30/' -e 's/item_icon_space = 22/item_icon_space = 12/' \
      -e 's/height = 34/height = 22/' -e 's/text = "Flashr stick  @SRV@"/text = "@SRV@"/' $W/theme/theme.txt > $W/theme/safe.txt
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
  echo "gfx: graphical menu ready ($st)" >> /run/flashr.log
}
# Bij het starten van de diensten: serveradres invullen (ook in GRUB zelf, vaste plek van 24 tekens)
gfx_start() {
  echo "S=$IP" > /run/srv
  [ -f /srv/www/grub/menu.cfg ] || return 0
  sed -i "s/@SRV@/$IP/g" /srv/www/grub/menu.cfg /srv/www/grub/theme/theme.txt /srv/www/grub/theme/safe.txt
  cp /srv/www/grub/menu.cfg /srv/tftp/grub/menu.cfg
  cp /lib/flashr/grub/grubx64.efi /run/grubx64.efi
  printf '%s________________________' "$IP" | head -c 24 | dd of=/run/grubx64.efi bs=1 seek=$(cat /lib/flashr/grub/srvoff) conv=notrunc 2>/dev/null
}
