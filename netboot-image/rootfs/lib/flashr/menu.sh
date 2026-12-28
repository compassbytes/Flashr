# Maakt het iPXE-menu uit de ISO's op de stick. Elke ISO wordt alleen-lezen gekoppeld;
# kernel en initrd komen uit de ISO zelf, met netwerk-opstartopties per soort systeem.
SRV=@SRV@
alias_of() { # naam uit ventoy.json (menu_alias), anders nette bestandsnaam
  a=$(awk -v img="$1" 'index($0,"\"image\": \"" img "\"") {f=1; next} f && /"alias"/ { sub(/.*"alias": "/,""); sub(/".*/,""); print; exit } f && /}/ {f=0}' /stick/ventoy/ventoy.json 2>/dev/null)
  [ -n "$a" ] && { echo "$a"; return; }
  b=${1##*/}; b=${b%.*}; echo "$b" | tr '_' ' '
}
folder_of() {
  case "$1" in /Linux/*) echo Linux;; /Server/*) echo Server;; /Tools/*) echo Tools;; /Windows/*) echo Windows;; /eigen/*) echo Own;; *) echo Other;; esac
}
folder_title() {
  case "$1" in Windows) echo "Windows";; Linux) echo "Linux";; Server) echo "Server & NAS";; Tools) echo "Tools & rescue";; Own) echo "My own ISOs";; *) echo "Other";; esac
}
# Eerste opstartregel uit de eigen bootconfig van de ISO: "kernel|initrd(s)|opties"
first_entry() {
  r=$1
  for c in boot/grub/loopback.cfg boot/grub/grub.cfg EFI/BOOT/grub.cfg EFI/boot/grub.cfg boot/grub2/grub.cfg isolinux/isolinux.cfg isolinux/txt.cfg isolinux/live.cfg syslinux/syslinux.cfg boot/syslinux/syslinux.cfg syslinux.cfg; do
    [ -f "$r/$c" ] || continue
    out=$(awk '
      { l=$0; gsub(/\r/,"",l); gsub(/^[ \t]+/,"",l); n=split(l,w,/[ \t]+/); c=tolower(w[1]); gsub(/[${}]/,"",c) }
      (c=="linux"||c=="linuxefi"||c=="linux16"||c=="linux_cmd") && !k { k=w[2]; a=""; for(i=3;i<=n;i++) a=a " " w[i]; next }
      (c=="initrd"||c=="initrdefi"||c=="initrd16"||c=="initrd_cmd") && k && !ir { for(i=2;i<=n;i++) ir=ir " " w[i]; next }
      c=="kernel" && !k { k=w[2]; next }
      c=="append" && k && a=="" { for(i=2;i<=n;i++) { if (w[i] ~ /^initrd=/) { x=w[i]; sub(/^initrd=/,"",x); gsub(/,/," ",x); ir=ir " " x } else a=a " " w[i] } }
      c=="}" && k { exit }
      END { if (k) print k "|" ir "|" a }' "$r/$c")
    [ -n "$out" ] && { echo "$out"; return 0; }
  done
  return 1
}
# Pad uit een bootconfig naar een pad binnen de ISO (zonder ($root), ${...} of /isolinux-relatief)
isopath() {
  p=$(echo "$1" | sed 's/^([^)]*)//; s/^\${[^}]*}//')
  case "$p" in /*) ;; *) p="/isolinux/$p"; [ -e "$2$p" ] || p="/${1}";; esac
  echo "$p"
}
drop_args() { # opties die naar het opstartmedium wijzen weghalen
  for w in $1; do case "$w" in
    *'$'*|initrd=*|iso-scan/filename=*|findiso=*|root=*|archisolabel=*|archisodevice=*|archisosearchuuid=*|archisosearchfilename=*|img_dev=*|img_loop=*|inst.stage2=*|inst.repo=*|cdrom-detect/*|live-media=*|live-media-path=*|bootfrom=*|vga=*|BOOT_IMAGE=*|rd.live.check|---|-- ) ;;
    *) printf ' %s' "$w";; esac; done
}
build_menu() {
  : > /run/names; : > /run/items; mkdir -p /srv/www/f /srv/www/m
  N=0
  find /stick -maxdepth 3 \( -iname '*.iso' \) -type f 2>/dev/null | grep -v -e '^/stick/ventoy/' -e '^/stick/persistence/' -e 'flashr-netserver' | sort > /run/isos
  while IFS= read -r f; do
    rel=${f#/stick}; folder=$(folder_of "$rel"); name=$(alias_of "$rel")
    N=$((N+1)); m=/srv/www/m/$N; mkdir -p $m
    ln -s "$f" /srv/www/f/$N.iso
    mount_iso "$f" $m
    echo "$N|$name" >> /run/names
    kind=sanboot; k=""; i=""; args=""
    # netboot.xyz is zelf een iPXE: die start rechtstreeks van hun site, een hele ISO via het netwerk blijft hangen
    case "$rel" in *netboot.xyz*|*netbootxyz*)
      echo "$folder|$name|xyz|$N|||" >> /run/items; echo "iso $N xyz $rel" >> /run/flashr.log; continue ;; esac
    if win_setup $N $m; then
      echo "$folder|$name|windows|$N|||" >> /run/items; echo "iso $N windows $rel" >> /run/flashr.log; continue
    fi
    ent=$(first_entry $m)
    if [ -n "$ent" ]; then
      k=$(isopath "${ent%%|*}" $m); rest=${ent#*|}; ir=${rest%%|*}; args=$(drop_args "${rest#*|}")
      i=""; for x in $ir; do x=$(isopath "$x" $m); [ -f "$m$x" ] && i="$i $x"; done
      [ -f "$m$k" ] || k=""
    fi
    U=http://$SRV/m/$N; ISO=http://$SRV/f/$N.iso
    if [ -n "$k" ]; then
      if [ -d $m/casper ]; then kind=linux; args="boot=casper ip=dhcp url=$ISO$(echo "$args" | sed 's/ boot=casper//g')"
      elif [ -f $m/live/filesystem.squashfs ]; then kind=linux
        # Is de rest van de ISO klein, dan de hele ISO: zo blijft alles wat erop staat beschikbaar
        x=$U/live/filesystem.squashfs; [ $(($(stat -L -c %s "$f") - $(stat -c %s $m/live/filesystem.squashfs))) -ge 536870912 ] || x=$ISO
        args="boot=live fetch=$x$(echo "$args" | sed 's/ boot=live//g')"
      elif [ -d $m/arch ] || [ -d $m/sysresccd ]; then
        d=arch; [ -d $m/sysresccd ] && d=sysresccd
        kind=linux; args="archisobasedir=$d archiso_http_srv=$U/ ip=dhcp$(echo "$args" | sed "s/ archisobasedir=[^ ]*//g")"
      elif [ -f $m/LiveOS/squashfs.img ]; then kind=linux; args="root=live:$ISO rd.live.image rd.neednet=1 ip=dhcp$args"
      elif [ -f $m/images/install.img ]; then kind=linux; args="inst.repo=$U/ ip=dhcp$args"
      elif [ -z "$i" ]; then kind=linux                     # alles-in-één kernel (bijv. ShredOS)
      else kind=try; fi
    fi
    # Memtest86+ en dergelijke: de ISO is niet meer dan één opstartprogramma, dat start rechtstreeks
    if [ -z "$k" ] && [ "$(find $m -type f | head -n 8 | wc -l)" -lt 8 ]; then
      x=$(ifind $m efi/boot/bootx64.efi); [ -z "$x" ] || { kind=single; k=${x#$m}; i=""; args=""; }
    fi
    echo "$folder|$name|$kind|$N|$k|$i|$args" >> /run/items
    echo "iso $N $kind $rel" >> /run/flashr.log
  done < /run/isos
  ITEMS=$(grep -c . /run/items)
  write_ipxe
  write_ipxe sb
  write_grub
}
# iPXE-regels om systeem $n te starten (variabelen uit de lus over /run/items)
boot_lines() {
  echo 'imgfree autoexec.ipxe ||'
  echo "echo Starting $(echo "$name" | tr -d '$|"')..."
  if [ "$kind" = xyz ]; then
    echo 'set ext lkrn'; echo 'iseq ${platform} efi && set ext efi ||'; echo 'console ||'
    echo 'chain --autofree http://boot.netboot.xyz/ipxe/netboot.xyz.${ext} || goto failed'
  elif [ "$kind" = single ]; then
    echo "kernel http://\${srv}/m/$n$k || goto failed"
  elif [ "$kind" = sanboot ]; then
    echo 'console ||'
    echo "sanboot --no-describe http://\${srv}/f/$n.iso || goto failed"
  elif [ "$kind" = windows ]; then
    . /srv/www/win/$n/paths
    # De hele ISO als dvd-station, tot de herstart. Dat doet flashriso.exe in WinPE zelf; via iPXE duurt de start minuten langer, dus alleen als het moet
    slow='#slow '; { [ -f /srv/www/win/$n/flashr.cmd ] && [ ! -f /srv/www/win/$n/slow ]; } || slow=
    echo "${slow}sanhook --drive 0xe0 iscsi:\${srv}::80::iqn.2025-12.com.compassbytes.flashr:iso$n ||"
    echo "kernel http://\${srv}/wimboot gui || goto failed"
    for x in winpeshl.ini flashr.cmd; do [ ! -f /srv/www/win/$n/$x ] || echo "initrd --name $x http://\${srv}/win/$n/$x $x || goto failed"; done
    [ -z "$slow" ] || echo "initrd --name flashriso.exe http://\${srv}/flashriso.exe flashriso.exe || goto failed"
    echo "initrd --name BCD http://\${srv}/m/$n$BCD BCD || goto failed"
    echo "initrd --name boot.sdi http://\${srv}/m/$n$SDI boot.sdi || goto failed"
    echo "initrd --name boot.wim http://\${srv}/m/$n$WIM boot.wim || goto failed"
  else
    il=""; j=0; for x in $i; do j=$((j+1)); il="$il initrd=i$j"; done
    echo "kernel http://\${srv}/m/$n$k$il $a || goto failed"
    j=0; for x in $i; do j=$((j+1)); echo "initrd --name i$j http://\${srv}/m/$n$x || goto failed"; done
    if [ -n "$SB" ]; then x=$(shim_of $n); [ -z "$x" ] || echo "shim http://\${srv}$x || goto failed"; fi
  fi
  # Scherm terug naar de gewone stand (memtest tekende anders op een te klein stuk scherm)
  echo 'console ||'
}
# Grootte en geschat geheugen (Ubuntu, Fedora en Debian live laden de ISO in het RAM)
need_of() {
  sz=$(stat -L -c %s /srv/www/f/$1.iso 2>/dev/null || echo 0)
  awk -v s="$sz" -v kind="$2" -v a="$3" 'BEGIN { g = s / 1073741824; r = 0
    if (kind == "windows") r = 4
    else if (kind == "linux" && (a ~ / url=/ || a ~ /root=live:/)) r = g + 1.5
    else if (kind == "linux" && (a ~ /fetch=/ || a ~ /archiso_http_srv=/)) r = g + 1
    else if (kind == "linux" && a ~ /inst\.repo=/) r = 3
    o = (g >= 1) ? sprintf("%.1f GB", g) : sprintf("%d MB", s / 1048576)
    if (r > 0) { r = (r == int(r)) ? r : int(r) + 1; if (r < 2) r = 2; o = o ", " r " GB RAM" }
    print o }'
}
# Ondertekende UEFI-lader (shim) in de ISO, of niets. Zonder start de kernel niet met Secure Boot aan.
shim_of() {
  f=$(ifind /srv/www/m/$1 efi/boot/bootx64.efi); [ -n "$f" ] || return 0
  pe=$(od -An -tu4 -j60 -N4 "$f" | tr -d ' ')
  sig=$(od -An -tu4 -j$((pe + 172)) -N4 "$f" | tr -d ' ')   # lengte van de handtekening (PE32+)
  [ "${sig:-0}" -gt 0 ] && echo "${f#/srv/www}"
}
# Flashr-achtergrond en kleuren voor alles wat iPXE zelf op het scherm zet
screen_lines() {
  echo 'console --x 1024 --y 768 --picture http://${srv}/bg.png --left 292 --right 58 --top 208 --bottom 150 || console --x 800 --y 600 || echo'
  printf '%s ||\n' "colour --rgb 0x$(theme_colour 'item_color = ' 0A1020) 0" "colour --rgb 0x$(theme_colour 'text screen: sel ' 0B63E5) 4" 'colour --rgb 0xffffff 7' \
    "colour --rgb 0x$(theme_colour 'HOTKEY_TIP@" color = ' 566176) 6" 'colour --rgb 0xd64545 1' \
    'cpair --foreground 0 --background 9 0' 'cpair --foreground 0 --background 9 1' 'cpair --foreground 7 --background 4 2' 'cpair --foreground 0 --background 9 3' 'cpair --foreground 1 --background 9 5'
}
# Kleur (RRGGBB) uit het thema van de stick: $1 = tekst ervoor, $2 = als het er niet staat.
# Zonder netboot/text.png (ouder thema) blijft het tekstscherm licht, met de kleuren die daarbij horen.
theme_colour() {
  c=; [ -f /stick/ventoy/theme/flashr/netboot/text.png ] && c=$(sed -n "s/.*$1\"\{0,1\}#\([0-9A-Fa-f]\{6\}\).*/\1/p" /stick/ventoy/theme/flashr/theme.txt | head -n 1)
  echo ${c:-$2}
}
# Achtergrond van het tekstscherm, met rechtsonder "FlashrNet v1.x" en het adres zoals in het grafische menu
text_picture() {
  t=/stick/ventoy/theme/flashr; b=$t/netboot/text.png; p=$t/pill.png
  if [ ! -f $b ]; then b=/run/text.png; p=/lib/flashr/grub/pill.png; [ -f $b ] || cp /srv/www/bg.png $b; fi
  # Eerst de versie, dan het adres: breedte van het adres tellen zoals net_badge in gfx.sh
  o=$(echo "$IP" | tr -cd 1 | wc -c); d=$(echo "$IP" | tr -cd . | wc -c); a=$(printf %s "$IP" | wc -c)
  l=$((1804 - o * 10 - d * 8 - (a - o - d) * 16 - 14 - 232))
  { echo "P $l 946 $p"; echo "T $((l + 50)) 954 x 2 FFFFFF 176 FlashrNet v$(cat /lib/flashr/version)"; echo "T 1804 954 r 2 $(theme_colour 'item_color = ' 0A1020) 600 $IP"; } |
    flashr-screen $b /lib/flashr/screen/font.bin /srv/www/bg.png 2>/dev/null || cp $b /srv/www/bg.png
}
# $1 = sb: menu voor pc's met Secure Boot aan (menu-sb.ipxe)
write_ipxe() {
  SB=$1; o=/srv/www/menu${SB:+-sb}.ipxe; mkdir -p /srv/www/boot
  {
    echo '#!ipxe'
    echo "set srv $SRV"
    screen_lines
    echo ':top'
    echo 'menu FlashrNet'
    for fo in Windows Linux Server Tools Own Other; do
      c=$(grep -c "^$fo|" /run/items); [ "$c" -gt 0 ] || continue
      echo "item dir_$fo $(folder_title $fo)  ($c)"
    done
    echo 'item --gap'
    echo 'item local Start this PC from its own disk'
    echo 'item reboot Restart this PC'
    echo 'choose sel || goto top'
    echo 'goto ${sel}'
    echo ':local'; echo 'exit 0'
    echo ':reboot'; echo 'reboot'
    for fo in Windows Linux Server Tools Own Other; do
      grep -q "^$fo|" /run/items || continue
      echo ":dir_$fo"
      echo "menu $(folder_title $fo)"
      grep "^$fo|" /run/items | while IFS='|' read -r _ name kind n k i a; do
        if [ -n "$SB" ] && [ $kind != windows ] && [ $kind != sanboot ] && [ -z "$(shim_of $n)" ]; then
          echo "item s$n $name  (needs Secure Boot off)"; continue
        fi
        case $kind in
          linux|windows) echo "item s$n $name   ($(need_of $n $kind "$a"))" ;;
          try) echo "item s$n $name  (may not work over the network)" ;;
          xyz) echo "item s$n $name  (needs internet)" ;;
          single) echo "item s$n $name" ;;
          sanboot) echo "item s$n $name  (whole ISO, older PCs only)" ;;
        esac
      done
      echo 'item --gap'; echo 'item top < Back'
      echo 'choose sel || goto top'; echo 'goto ${sel}'
    done
    while IFS='|' read -r _ name kind n k i a; do
      echo ":s$n"; boot_lines; echo 'boot || goto failed'
      # los opstartscript per systeem, voor de keuze uit het grafische menu
      [ -n "$SB" ] || { echo '#!ipxe'; echo "set srv $SRV"; screen_lines; boot_lines; echo 'boot || goto failed'; echo ':failed'
        echo 'echo Starting failed. Press a key to go back to the menu.'; echo 'prompt'; echo "chain --replace http://$SRV/menu.ipxe"; } > /srv/www/boot/$n.ipxe
    done < /run/items
    echo ':failed'
    echo 'echo Starting failed. Press a key to go back to the menu.'
    echo 'prompt'; echo "chain --replace http://$SRV/menu${SB:+-sb}.ipxe"
  } > $o
}

# ISO koppelen: eerst iso9660, Windows-ISO's (alleen UDF) daarna als udf
mount_iso() {
  mount -o ro,loop -t iso9660 "$1" $2 2>/dev/null
  if [ ! -d $2/boot ] && [ ! -d $2/casper ] && [ ! -d $2/live ] && [ ! -d $2/isolinux ] && [ ! -d $2/EFI ] && [ ! -d $2/efi ]; then
    umount $2 2>/dev/null; mount -o ro,loop -t udf "$1" $2 2>/dev/null || mount -o ro,loop -t iso9660 "$1" $2 2>/dev/null
  fi
}
win_cmd() { sed -e 's/\r$//' -e '/@FIND@/r /run/find.cmd' -e '/@FIND@/d' -e "s/@N@/$2/g" /lib/flashr/$1 | sed 's/$/\r/'; }
ifind() { find "$1" -maxdepth 4 -ipath "$1/$2" 2>/dev/null | head -n 1; }
# Windows en WinPE: wimboot start boot.wim, met de ISO als dvd-station. flashr.cmd start daarna setup (reserve: de ISO als netwerkmap).
win_setup() {
  n=$1; m=$2
  WIM=$(ifind $m sources/boot.wim); [ -n "$WIM" ] || return 1
  SETUP=$(ifind $m setup.exe)
  BCD=$(ifind $m boot/bcd); [ -n "$BCD" ] || BCD=$(ifind $m efi/microsoft/boot/bcd)
  SDI=$(ifind $m boot/boot.sdi); [ -n "$BCD" ] && [ -n "$SDI" ] || return 1
  d=/srv/www/win/$n; mkdir -p $d
  echo "WIM=${WIM#$m}; BCD=${BCD#$m}; SDI=${SDI#$m}" > $d/paths
  flashr-httpd find $n > /run/find.cmd
  if [ -z "$SETUP" ]; then # eigen WinPE: alleen wachten op de schijf, daarna doet hij wat hij altijd doet
    flashr-httpd winpe "$WIM" > $d/winpeshl.ini; r=$?
    [ $r != 32 ] || touch $d/slow # 32-bit: flashriso.exe werkt daar niet
    [ $r = 0 ] || [ $r = 32 ] || { rm $d/winpeshl.ini; echo "iso $n: boot.wim could not be read" >> /run/flashr.log; return 0; }
    win_cmd winpe.cmd $n > $d/flashr.cmd
    return 0
  fi
  printf '[LaunchApps]\r\n"%%SYSTEMROOT%%\\System32\\cmd.exe", "/c %%SYSTEMROOT%%\\System32\\flashr.cmd"\r\n' > $d/winpeshl.ini
  win_cmd flashr.cmd $n > $d/flashr.cmd
  # ksmbd (kernel 6.8) wil schrijfrechten op de mount om bestanden te openen: overlay op tmpfs,
  # de share zelf blijft alleen-lezen.
  modprobe -q overlay; o=/run/ov/$n; mkdir -p $o/u $o/w /srv/smb/$n
  mount -t overlay overlay -o lowerdir=$m,upperdir=$o/u,workdir=$o/w /srv/smb/$n 2>>/run/flashr.log
  printf '[win%s]\n  path = /srv/smb/%s\n  read only = yes\n  browseable = yes\n\n' $n $n >> /run/ksmbd-shares.conf
  return 0
}
