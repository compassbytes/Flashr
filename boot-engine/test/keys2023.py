#!/usr/bin/env python3
"""UEFI-instellingen van een pc die alleen de Secure Boot-sleutel van 2023 kent (Microsoft UEFI CA 2023), voor PC=nieuw23 in vmtest.py.
De sleutel komt uit de handtekening van een shim. Gebruik: keys2023.py shimx64.efi uit.fd (pip install virt-firmware)"""
import re, struct, subprocess, sys
b = open(sys.argv[1], "rb").read(); pe = struct.unpack_from("<I", b, 60)[0]; at, size = struct.unpack_from("<II", b, pe + 168); end = at + size; found = None
while at < end:
    n = struct.unpack_from("<I", b, at)[0]
    pem = subprocess.run(["openssl", "pkcs7", "-inform", "DER", "-print_certs"], input=b[at + 8:at + n], capture_output=True).stdout.decode()
    for c in re.findall("-----BEGIN.*?END CERTIFICATE-----", pem, re.S):
        if subprocess.run(["openssl", "x509", "-noout", "-subject"], input=c, capture_output=True, text=True).stdout.strip().endswith("Microsoft UEFI CA 2023"): found = c
    at += (n + 7) & ~7
open("ca2023.pem", "w").write(found + "\n")
subprocess.run("openssl req -x509 -newkey rsa:2048 -nodes -keyout pk.key -out pk.pem -days 3650 -subj /CN=test".split(), check=True, capture_output=True); pk = "pk.pem"; me = "77fa9abd-0359-4d32-bd60-28f4e78f784b"
# Windows zelf heeft een eigen sleutel van 2023
import virt.firmware; WINDOWS = virt.firmware.__path__[0] + "/certs/microsoft.com/windows-2023.pem"
subprocess.run(["virt-fw-vars", "-i", "/usr/share/OVMF/OVMF_VARS_4M.fd", "-o", sys.argv[2], "--set-pk", me, pk, "--add-kek", me, pk, "--add-db", me, "ca2023.pem", "--add-db", me, WINDOWS, "--sb"], check=True)
