// FlashrNet without a router: does this PC hand out addresses, and does it stay quiet when there is a router?
// Usage: node tools/try_direct.mjs <program> <network card> <on|foreign>
import { spawn } from "node:child_process";
import dgram from "node:dgram";
const [exe, card, want] = process.argv.slice(2);
const p = spawn(exe, ["--netserver"], { stdio: ["pipe", "pipe", "inherit"] });
let state = "", ip = "", bad = 0;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const check = (ok, what) => { console.log(ok ? "ok  " : "FAIL", what); if (!ok) bad = 1; };
p.stdout.on("data", (d) => { for (const l of String(d).split("\n").filter(Boolean)) { console.log("    " + l.slice(0, 220)); try { const v = JSON.parse(l); if (v.ev === "dhcp") state = v.state; if (v.ev === "ready") ip = v.ip; } catch { /* half a line */ } } });
p.stdin.write(JSON.stringify({ ip: "", iface: card, direct: true, port: 8099, items: [], firewall: true, opts: {} }) + "\n");
for (let i = 0; i < 60 && state !== want; i++) await wait(500);
check(state === want, `${card}: ${state}`);
// Ask for an address like a PC that starts from the network (type 1 = discover)
const ask = () => new Promise((done) => {
  const q = Buffer.alloc(240); q[0] = 1; q[1] = 1; q[2] = 6; q.writeUInt32BE(0x1234, 4); Buffer.from([2, 0, 0, 1, 2, 3]).copy(q, 28); Buffer.from([99, 130, 83, 99]).copy(q, 236);
  const s = dgram.createSocket("udp4"); const end = (v) => { clearTimeout(t); s.close(); done(v); };
  const t = setTimeout(() => end(null), 3000);
  s.on("message", (m) => end(m)); s.on("error", (e) => { console.log("    " + e); end(null); });
  s.bind(0, ip, () => s.send(Buffer.concat([q, Buffer.from([53, 1, 1, 60, 9]), Buffer.from("PXEClient"), Buffer.from([93, 2, 0, 7, 255])]), 67, ip));
});
const r = await ask();
if (want === "on") check(r && [...r.subarray(16, 19)].join(".") === ip.split(".").slice(0, 3).join(".") && r.subarray(108).toString("latin1").startsWith("sb/snponly-shim.efi"), `address ${r && [...r.subarray(16, 20)].join(".")}`);
else check(!r, "no address handed out");
p.stdin.write('{"cmd":"stop"}\n');
await Promise.race([new Promise((d) => p.on("exit", d)), wait(20000)]);
p.kill(); process.exit(bad);
