#!/usr/bin/env python3
"""Packs the setup as a .intunewin file for Microsoft Intune (Win32 app).

Usage: intunewin.py <setup.exe> <output.intunewin>
Inside the package the setup always has the same name, so the install command in Intune never changes.
Same layout as the Win32 Content Prep Tool: zip, AES-256-CBC, HMAC-SHA256 in front, plus Detection.xml.
"""
import base64, hashlib, hmac, io, os, subprocess, sys, zipfile
from xml.sax.saxutils import escape

setup, out = sys.argv[1:3]
name = "Flashr_Intune_x64-setup.exe"
buf = io.BytesIO()
with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as z: z.write(setup, name)
plain = buf.getvalue()
key, mackey, iv = os.urandom(32), os.urandom(32), os.urandom(16)
aes = lambda way, d: subprocess.run(["openssl", "enc", way, "-aes-256-cbc", "-K", key.hex(), "-iv", iv.hex()], input=d, capture_output=True, check=True).stdout
body = iv + aes("-e", plain)
mac = hmac.new(mackey, body, hashlib.sha256).digest()
b = lambda d: base64.b64encode(d).decode()
xml = f'''<ApplicationInfo xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" ToolVersion="1.8.6.0">
  <Name>{escape(name)}</Name>
  <UnencryptedContentSize>{len(plain)}</UnencryptedContentSize>
  <FileName>IntunePackage.intunewin</FileName>
  <SetupFile>{escape(name)}</SetupFile>
  <EncryptionInfo>
    <EncryptionKey>{b(key)}</EncryptionKey>
    <MacKey>{b(mackey)}</MacKey>
    <InitializationVector>{b(iv)}</InitializationVector>
    <Mac>{b(mac)}</Mac>
    <ProfileIdentifier>ProfileVersion1</ProfileIdentifier>
    <FileDigest>{b(hashlib.sha256(plain).digest())}</FileDigest>
    <FileDigestAlgorithm>SHA256</FileDigestAlgorithm>
  </EncryptionInfo>
</ApplicationInfo>'''
with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as z:
    z.writestr("IntuneWinPackage/Contents/IntunePackage.intunewin", mac + body)
    z.writestr("IntuneWinPackage/Metadata/Detection.xml", xml)
# Unpack it again: this must give exactly the same setup
d = zipfile.ZipFile(out).read("IntuneWinPackage/Contents/IntunePackage.intunewin")
assert hmac.new(mackey, d[32:], hashlib.sha256).digest() == d[:32]
assert zipfile.ZipFile(io.BytesIO(aes("-d", d[48:]))).read(name) == open(setup, "rb").read()
print("ok", out, os.path.getsize(out))
