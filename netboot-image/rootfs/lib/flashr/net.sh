# Stuurprogramma's, stick zoeken, netwerk en diensten.
load_drivers() {
  for pass in 1 2 3; do
    for a in $(cat /sys/bus/*/devices/*/modalias 2>/dev/null | sort -u); do modprobe -q "$a" 2>/dev/null; done
    modprobe -qa usb_storage uas sd_mod exfat ntfs3 isofs udf vfat nls_utf8 nls_cp437 nls_iso8859_1 usbhid hid_generic atkbd 2>/dev/null
    sleep 1
  done
}
# De Flashr-stick: datapartitie met flashr.json of ventoy/ventoy.json, alleen-lezen.
find_stick() {
  for try in $(seq 1 15); do
    for d in /sys/class/block/*; do
      n=${d##*/}; case "$n" in loop*|ram*|sr*|dm-*) continue;; esac
      for t in exfat ntfs3 vfat; do
        mount -o ro -t $t /dev/$n /stick 2>/dev/null || continue
        if [ -f /stick/flashr.json ] || [ -f /stick/ventoy/ventoy.json ]; then STICKDEV=$n; echo "stick: $n ($t)" >>/run/flashr.log; return 0; fi
        umount /stick
      done
    done
    sleep 1
  done
  return 1
}
# Netwerk: bekabelde kaart met verbinding. DHCP van de router gevonden = proxy-modus;
# geen DHCP (directe kabel tussen twee pc's) = Flashr deelt zelf adressen uit.
net_up() {
  IF=""
  for i in /sys/class/net/*; do n=${i##*/}; [ "$n" = lo ] && continue; [ -d $i/wireless ] && continue; ip link set $n up 2>/dev/null; done
  t=0
  while [ -z "$IF" ]; do
    for i in /sys/class/net/*; do n=${i##*/}; [ "$n" = lo ] && continue; [ -d $i/wireless ] && continue
      [ "$(cat $i/carrier 2>/dev/null)" = 1 ] && { IF=$n; break; }; done
    [ -n "$IF" ] && break
    t=$((t+1)); [ $t -gt 600 ] && return 1
    [ $t = 3 ] && ui_step "Starting network server" "Plug in a network cable (no Wi-Fi)..."
    sleep 1
  done
  ui_step "Starting network server" "Connecting to the network ($IF)..."
  rm -f /run/lease
  udhcpc -i $IF -n -q -t 5 -T 2 -s /lib/flashr/udhcpc.sh >>/run/flashr.log 2>&1
  if [ -f /run/lease ]; then
    . /run/lease; MODE=proxy; IP=$ip
    NET=$(ipcalc -n $ip/$mask | cut -d= -f2)
  else
    MODE=direct; IP=10.42.0.1
    ip addr add 10.42.0.1/24 dev $IF
  fi
  echo "net: $IF $MODE $IP" >> /run/flashr.log
}
start_services() {
  cp /lib/flashr/ipxe/* /srv/tftp/
  # iPXE haalt eerst flashr.ipxe via TFTP: dat kiest grafisch menu, tekstmenu of het gekozen systeem
  printf '#!ipxe\nchain --replace http://${flashr-srv}/cgi-bin/first\n' > /srv/tftp/flashr.ipxe
  {
    echo "port=0"; echo "interface=$IF"; echo "bind-interfaces"
    echo "log-dhcp"; echo "log-facility=/run/dnsmasq.log"; echo "dhcp-leasefile=/run/dnsmasq.leases"
    echo "enable-tftp"; echo "tftp-root=/srv/tftp"
    echo "dhcp-match=set:efi64,option:client-arch,7"; echo "dhcp-match=set:efi64,option:client-arch,9"
    echo "dhcp-userclass=set:ipxe,iPXE"
    if [ "$MODE" = proxy ]; then
      echo "dhcp-range=$NET,proxy"
      echo 'pxe-service=x86PC,"Flashr network boot",undionly.kpxe'
      echo 'pxe-service=X86-64_EFI,"Flashr network boot",snponly.efi'
      echo 'pxe-service=BC_EFI,"Flashr network boot",snponly.efi'
    else
      echo "dhcp-range=10.42.0.100,10.42.0.200,255.255.255.0,2h"
      echo "dhcp-option=3"; echo "dhcp-option=6"
      echo "dhcp-boot=tag:efi64,snponly.efi"; echo "dhcp-boot=tag:!efi64,undionly.kpxe"
    fi
  } > /run/dnsmasq.conf
  sed -i "s/@SRV@/$IP/g" /srv/www/menu.ipxe /srv/www/boot/*.ipxe /srv/www/win/*/flashr.cmd 2>/dev/null
  gfx_start
  # Windows-installaties: ISO's als alleen-lezen netwerkmap (ksmbd), gebruiker flashr/flashr
  if [ -s /run/ksmbd-shares.conf ]; then
    mkdir -p /etc/ksmbd
    printf '[global]\n  netbios name = FLASHR\n  server signing = auto\n  server min protocol = SMB2_10\n  map to guest = never\n\n' > /etc/ksmbd/ksmbd.conf
    cat /run/ksmbd-shares.conf >> /etc/ksmbd/ksmbd.conf
    modprobe -qa cmac ccm gcm md4 aesni_intel ksmbd
    ksmbd.adduser -a -p flashr flashr >>/run/flashr.log 2>&1
    ksmbd.mountd >>/run/flashr.log 2>&1
  fi
  dnsmasq -C /run/dnsmasq.conf --pid-file=/run/dnsmasq.pid >>/run/flashr.log 2>&1
  flashr-httpd 80 /srv/www 2>>/run/httpd.log &
}
stop_all() { ksmbd.control -s 2>/dev/null; kill $(cat /run/dnsmasq.pid 2>/dev/null) 2>/dev/null; killall flashr-httpd 2>/dev/null; umount /srv/smb/* /srv/www/m/* 2>/dev/null; umount /stick 2>/dev/null; }
# Verbonden pc's: IP + wat ze aan het opstarten zijn (uit het HTTP-logboek).
clients_list() {
  [ -f /run/httpd.log ] || return 0
  sed -n 's/^\[*\(::ffff:\)*\([0-9.]*\)\]*:[0-9]*: url:\([^ ?]*\).*/\2 \3/p' /run/httpd.log | awk -v names=/run/names '
    BEGIN { while ((getline l < names) > 0) { split(l, a, "|"); nm[a[1]] = a[2] } }
    { ip=$1; u=$2; w=""
      if (u ~ /^\/(menu\.ipxe|cgi-bin\/first|grub\/menu)/) w="In the Flashr menu"
      else if (u ~ /^\/(m|f)\/[0-9]+/) { split(u, p, "/"); w="Starting " nm[p[3]] }
      if (w != "") { if (!(ip in last)) order[++k]=ip; last[ip]=w } }
    END { for (i=1;i<=k;i++) print order[i] "|" last[order[i]] }'
}
clients_count() { clients_list | wc -l; }
