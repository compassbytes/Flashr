# Alleen voor testen in een VM: gedraag je als gewone router-DHCP (192.168.77.1).
load_drivers
for i in /sys/class/net/*; do n=${i##*/}; [ $n = lo ] || { ip link set $n up; ip addr add 192.168.77.1/24 dev $n; IF=$n; }; done
printf 'start 192.168.77.50\nend 192.168.77.90\ninterface %s\noption subnet 255.255.255.0\noption router 192.168.77.1\nlease_file /run/udhcpd.leases\n' $IF > /run/udhcpd.conf
touch /run/udhcpd.leases; udhcpd -f /run/udhcpd.conf >/dev/console 2>&1 &
echo "test DHCP running on $IF"; while :; do sleep 3600; done
