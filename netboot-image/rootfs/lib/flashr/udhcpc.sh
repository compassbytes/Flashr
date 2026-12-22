#!/bin/sh
# udhcpc-script: alleen adres zetten en bewaren (geen DNS nodig)
case "$1" in
  bound|renew)
    ip addr flush dev $interface; ip addr add $ip/${mask:-24} dev $interface
    echo "ip=$ip; mask=${mask:-24}; router=$router" > /run/lease ;;
esac
