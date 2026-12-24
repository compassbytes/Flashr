import dgram from "node:dgram";
const got = {};
for (const [n, a] of [["ip", "10.42.0.1"], ["any", "0.0.0.0"]]) {
  const s = dgram.createSocket({ type: "udp4", reuseAddr: true }); got[n] = [];
  s.on("message", (m, r) => got[n].push(`${r.address}:${r.port} t${m[242]} ${m.subarray(28, 34).toString("hex")}`)); s.on("error", (e) => got[n].push(String(e)));
  if (process.argv[2].includes(n)) s.bind(67, a, () => { try { s.setBroadcast(true); } catch {} });
}
setTimeout(() => { console.log(process.argv[2], JSON.stringify(got)); process.exit(0); }, 14000);
