// Uses every function of the running Windows app the way its screens do, on two virtual sticks, and times each one.
// Usage: node tools/try_functions.mjs <disk number 1> <disk number 2> <empty work folder>
import { chromium } from "playwright-core";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
const [one, two, work] = process.argv.slice(2);
let b; for (let i = 0; i < 90 && !b; i++) { b = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => null); if (!b) await new Promise((r) => setTimeout(r, 1000)); }
if (!b) { console.log("FAIL no screen"); process.exit(1); }
let p; for (let i = 0; i < 30 && !p; i++) { p = b.contexts().flatMap((c) => c.pages()).find((x) => !x.url().includes("splash") && x.url().includes("tauri")); if (!p) await new Promise((r) => setTimeout(r, 1000)); }
const errors = []; p.on("pageerror", (e) => errors.push(e.message)); p.on("console", (m) => m.type() === "error" && errors.push(m.text()));
await p.waitForTimeout(12000);
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** A command of the app. Bytes come back as their number. */
const call = async (cmd, args = {}) => { const r = await p.evaluate(async ([c, a]) => { try { const v = await window.__TAURI_INTERNALS__.invoke(c, a); return { v: v instanceof ArrayBuffer ? v.byteLength : v }; } catch (e) { return { e: String(e?.message ?? e) }; } }, [cmd, args]); if (r.e !== undefined) throw new Error(r.e); return r.v; };
const refused = async (cmd, args, what) => { try { await call(cmd, args); } catch (e) { if (what && !what.test(e.message)) throw new Error("other answer: " + e.message); return e.message.slice(0, 90); } throw new Error("was not refused"); };
let bad = 0; const times = [];
const step = async (name, f) => { const t = Date.now(); try { let stop; const said = await Promise.race([f(), new Promise((_, no) => { stop = setTimeout(() => no(new Error("takes longer than 6 minutes")), 360000); })]).finally(() => clearTimeout(stop)); times.push([name, Date.now() - t]); console.log("ok  ", `${name} (${Date.now() - t} ms)`, said === undefined || said === null ? "" : (typeof said === "string" ? said : JSON.stringify(said)).slice(0, 260)); } catch (e) { bad++; console.log("FAIL", `${name} (${Date.now() - t} ms)`, String(e.message ?? e).split("\n").slice(0, 6).join(" | ").slice(0, 700)); } };
const need = (ok, what) => { if (!ok) throw new Error(typeof what === "string" ? what : JSON.stringify(what)); return typeof what === "string" ? what : undefined; };
const disk = async (id) => (await call("list_disks")).find((d) => d.id === id);
const sha = (f) => createHash("sha256").update(fs.readFileSync(f)).digest("hex");
const build = (diskId, o) => call("start_build", { req: { diskId, itemIds: [], customIsos: [], mode: "fresh", gpt: true, secureBoot: true, filesystem: "ntfs", reserveMb: 0, job: "wizard", bootStyle: "light", ...o } });
const cat = await call("get_catalog"), file = (id) => cat.items.find((i) => i.id === id)?.file;
const small = ["memtest86plus", "supergrub2", "netbootxyz"];

// This PC, no stick yet
await step("platform", () => call("platform"));
await step("catalog", () => need(cat.items.length > 50, cat.items.length + " items"));
await step("list of sticks", async () => { const l = await call("list_disks"); need(l.length === 2, l); return l.map((d) => `${d.name} ${d.sizeBytes}`).join(", "); });
await step("list of sticks: same as Windows says", async () => {
  const w = JSON.parse(execFileSync("powershell", ["-NoProfile", "-Command", "ConvertTo-Json -Compress @(Get-Disk | ForEach-Object { $n = $_.Number; $v = Get-Partition -DiskNumber $n -ErrorAction SilentlyContinue | Get-Volume -ErrorAction SilentlyContinue | Where-Object DriveLetter | Select-Object -First 1; @{ id = \"$n\"; name = \"$($_.FriendlyName)\".Trim(); size = $_.Size; serial = \"$($_.SerialNumber)\".Trim(); health = \"$($_.HealthStatus)\"; letter = \"$($v.DriveLetter)\"; fs = \"$($v.FileSystem)\"; free = $v.SizeRemaining } })"]).toString());
  for (const d of await call("list_disks")) { const x = w.find((y) => y.id === d.id); need(x && x.name === d.name && x.size === d.sizeBytes && x.serial === (d.serial ?? "") && x.health === d.health && x.letter + ":\\" === d.mount && x.fs === d.filesystem && Math.abs(x.free - d.freeBytes) < 1e6, [x, d]); }
});
await step("other disks are refused", () => refused("wipe_disk", { diskId: "0", filesystem: "exfat", label: "X", gpt: false, passes: 0 }, /not a USB/));
fs.mkdirSync(work + "\\files\\sub", { recursive: true }); const src = work + "\\files";
fs.writeFileSync(src + "\\note é.txt", "hello wörld"); fs.writeFileSync(src + "\\sub\\big.bin", Buffer.alloc(30e6, 7)); fs.writeFileSync(src + "\\empty.txt", "");
await p.screenshot({ path: src + "\\photo.png" });
await step("explorer: places", async () => need((await call("fs_places")).drives.length > 0, "no drives"));
await step("explorer: list", async () => { const l = await call("fs_list", { path: src }); need(l.length === 4, l); return l.map((x) => `${x.name}:${x.kind}`).join(" "); });
await step("explorer: size of a folder", async () => { const i = await call("fs_info", { path: src }); need(i.files === 4 && i.bytes > 30e6, i); });
await step("explorer: large list", async () => need((await call("fs_list", { path: "C:\\Windows\\System32" })).length > 1000, "short"));
await step("explorer: text", async () => need((await call("fs_text", { path: src + "\\note é.txt" })).includes("wörld"), "text"));
await step("explorer: small picture", async () => need(await call("fs_image", { path: src + "\\photo.png", max: 200 }) > 500, "picture"));
await step("settings: own folder for downloads", async () => { fs.mkdirSync(work + "\\lib"); await call("set_library_location", { dir: work + "\\lib" }); return call("library_location"); });
await step("downloads: fetch", async () => { await call("library_fetch", { ids: small, job: "catalog" }); const l = await call("library_list"); need(l.length === 3, l); });
await step("downloads: fetch again", () => call("library_fetch", { ids: small, job: "catalog" }));
await step("checksum", async () => { const f = work + "\\lib\\" + file("supergrub2"); for (const a of ["sha256", "sha512", "md5"]) { const h = await call("hash_file", { path: f, algo: a }); need(h === createHash(a).update(fs.readFileSync(f)).digest("hex"), a + " " + h); } });
await step("look into an ISO", () => call("inspect_image", { path: work + "\\lib\\" + file("supergrub2") }));
await step("look into something else", async () => { try { return await call("inspect_image", { path: src + "\\note é.txt" }); } catch (e) { return e.message; } });
await step("downloads: remove one", async () => { await call("library_remove", { file: file("netbootxyz") }); need((await call("library_list")).length === 2, "still there"); });
await step("use of space on this PC", () => call("pc_usage"));
for (const what of ["partial", "cache"]) await step("clean up: " + what, () => call("pc_clean", { what }));
await step("clean up: unknown", () => refused("pc_clean", { what: "all" }));
await step("updates: setting", async () => { const v = await call("auto_update"); await call("set_auto_update", { on: !v }); need(await call("auto_update") === !v, "not kept"); await call("set_auto_update", { on: v }); });
await step("updates: check", () => call("check_updates"));
await step("updates: start check", () => call("startup_check"));
await step("updates: waiting", () => call("pending_update"));
await step("smart app control", () => call("smart_app_control"));
await step("report", async () => { const f = await call("save_report", { name: "try-report", content: "text" }); need(fs.readFileSync(f, "utf8") === "text", f); });
await step("stick set: save and open", async () => { const f = await call("set_save", { name: "try", ext: "flashr", data: [...Buffer.from('{"flashr":1}')] }); return (await call("set_read", { path: f })).slice(0, 60); });
await step("stick set: started with", () => call("set_started"));

// Making a stick
await step("make a stick", async () => { await build(one, { itemIds: [...small, "gparted"], customIsos: [work + "\\lib\\" + file("supergrub2")], extraDir: "Extra files", useLibrary: true }); const d = await disk(one); need(d.hasEngine && d.mount && d.filesystem === "NTFS", d); return d.mount; });
const root = (await disk(one))?.mount ?? "?:\\", tools = root + "Tools\\";
await step("  contents are right", async () => { for (const i of cat.items.filter((i) => [...small, "gparted"].includes(i.id))) { const f = [root + i.file, tools + i.file, root + "Linux\\" + i.file, root + "Server\\" + i.file].find(fs.existsSync); need(f, i.file + " is missing"); if (i.sha256 && /iso$/.test(i.url)) need(sha(f) === i.sha256.toLowerCase(), i.file); } });
await step("installed", async () => { const l = await call("installed_items", { diskId: one }); need(l.length === 4, l); return l; });
await step("ready for Secure Boot", async () => { const m = JSON.parse(fs.readFileSync(root + "flashr.json", "utf8")).secureBoot; need(m.ready.some((x) => /GParted/.test(x)), m); return m; });
await step("status", async () => { const s = await call("stick_status", { diskId: one }); need(s.engine === s.engineLatest && s.theme === s.themeLatest, s); return s; });
await step("folder list", () => call("disk_contents", { diskId: one }));
await step("old versions", async () => need((await call("outdated_items", { diskId: one })).length === 0, "outdated right away"));
await step("check files", async () => { const l = await call("verify_files", { diskId: one }); need(l.length >= 4 && l.every((x) => x.ok || x.unsure || x.first), l); return l; });
await step("check files: finds damage", async () => { const f = tools + file("supergrub2"), h = fs.openSync(f, "r+"); fs.writeSync(h, Buffer.from("broken"), 0, 6, 9e6); fs.closeSync(h); const l = await call("verify_files", { diskId: one }); need(l.some((x) => !x.ok && !x.unsure && !x.first), l); fs.copyFileSync(work + "\\lib\\" + file("supergrub2"), f); });
await step("own files", async () => [await call("own_files", { diskId: one }), await call("own_sizes", { diskId: one })]);
await step("add to a stick", async () => { await build(one, { mode: "update", itemIds: ["hdat2"], job: "catalog" }); need((await call("installed_items", { diskId: one })).includes("hdat2"), "not there"); });
await step("add an own ISO", async () => { fs.copyFileSync(work + "\\lib\\" + file("supergrub2"), work + "\\my own.iso"); await build(one, { mode: "update", customIsos: [work + "\\my own.iso"], job: "files" }); const l = await call("own_files", { diskId: one }); need(l.includes("my own.iso"), l); });
await step("remove an own ISO", async () => { await call("remove_own", { diskId: one, name: "my own.iso" }); need(!(await call("own_files", { diskId: one })).includes("my own.iso"), "still there"); });
await step("remove a system", async () => { await call("remove_item", { diskId: one, itemId: "hdat2" }); need(!(await call("installed_items", { diskId: one })).includes("hdat2"), "still there"); });
await step("cancel a download", async () => { const t = Date.now(), run = build(one, { mode: "update", itemIds: ["clonezilla", "hdat2"], job: "catalog" }).then(() => "finished", (e) => e.message); await wait(2500); const c = Date.now(); await call("cancel_downloads", { job: "catalog", item: null }); const r = await run; need(!fs.existsSync(tools + file("clonezilla")), "file left: " + r); need(!fs.readdirSync(tools).some((f) => f.endsWith(".part")), "part left"); return `${r}, stopped in ${Date.now() - c} ms`; });
await step("leave one out", async () => { const run = build(one, { mode: "update", itemIds: ["clonezilla", "hdat2"], job: "catalog" }).then(() => "finished", (e) => e.message); await wait(1500); await call("cancel_downloads", { job: "catalog", item: "clonezilla" }); const r = await run, l = await call("installed_items", { diskId: one }); need(!l.includes("clonezilla") && l.includes("hdat2"), [r, l]); return r; });
for (const style of ["dark", "aurora", "light"]) await step("look of the start menu: " + style, async () => { await call("update_stick", { diskId: one, style }); need((await call("stick_status", { diskId: one })).style === style, "not kept"); });
await step("password", async () => { await call("set_password", { diskId: one, password: "geheim é1" }); need(await call("has_password", { diskId: one }), "none"); need(await call("check_password", { diskId: one, password: "geheim é1" }), "right one refused"); need(!await call("check_password", { diskId: one, password: "x" }), "wrong one works"); await call("set_password", { diskId: one, password: null }); need(!await call("has_password", { diskId: one }), "still there"); });
await step("keep changes", async () => { const u = cat.items.find((i) => i.id === "ubuntu-desktop"), f = root + "Linux\\" + u.file; fs.mkdirSync(root + "Linux", { recursive: true }); fs.writeFileSync(f, Buffer.alloc(1e6)); const l = await call("persist_list", { diskId: one }); need(l.length === 1, l); await call("persist_set", { diskId: one, id: u.id, gb: 1 }); need((await call("persist_list", { diskId: one }))[0].gb === 1, "not made"); await call("persist_set", { diskId: one, id: u.id, gb: 0 }); need((await call("persist_list", { diskId: one }))[0].gb === 0, "still there"); await call("remove_item", { diskId: one, itemId: u.id }); });
await step("FlashrNet on the stick", async () => { await call("netserver_set", { diskId: one, on: true }); const s = await call("netserver_status", { diskId: one }); need(s.ready && s.on, s); await call("netserver_toggle", { diskId: one, on: false }); need(!(await call("netserver_status", { diskId: one })).on, "still on"); await call("netserver_set", { diskId: one, on: false }); need(!(await call("netserver_status", { diskId: one })).ready, "still there"); return s; });
await step("clean up the stick", async () => { fs.writeFileSync(tools + "left.iso.part", "x".repeat(5000)); const j = await call("stick_junk", { diskId: one }); need(j.length === 1, j); need(await call("stick_clean", { diskId: one, names: ["left.iso.part"] }) === 5000, "size"); need(!fs.existsSync(tools + "left.iso.part"), "still there"); });
await step("broken start partition is made again", async () => {
  const ps = (c) => execFileSync("powershell", ["-NoProfile", "-Command", c]).toString().trim(), f = Number(ps(`(Get-Partition -DiskNumber ${one} -PartitionNumber 3).Offset`));
  ps(`Set-Disk -Number ${one} -IsOffline $true`); const h = fs.openSync(`\\\\.\\PhysicalDrive${one}`, "r+"), v = Buffer.alloc(512); fs.readSync(h, v, 0, 512, f);
  const data = f + 512 * (v.readUInt16LE(14) + v[16] * v.readUInt32LE(36)); need(v.toString("latin1", 82, 87) === "FAT32", "no FAT32");
  // The folders themselves: random bytes instead of names
  fs.writeSync(h, Buffer.from(Array.from({ length: 65536 }, () => 1 + Math.floor(Math.random() * 255))), 0, 65536, data); fs.closeSync(h); ps(`Set-Disk -Number ${one} -IsOffline $false`); await wait(4000);
  await call("update_stick", { diskId: one, style: "dark" }); const path = `\\\\?\\GLOBALROOT\\Device\\Harddisk${one}\\Partition3\\`; const st = JSON.parse(ps(`[IO.File]::ReadAllText('${path}flashr.json')`)), k = Object.keys(st.items); need(k.length === 1, st);
  const sizes = ps(`Get-ChildItem -LiteralPath '${path}v\\${k[0]}' | ForEach-Object Length`); need(sizes.split(/\s+/).every((x) => x > 1e6), sizes); const m = JSON.parse(fs.readFileSync(root + "flashr.json", "utf8")).secureBoot; need(m.ready.length === 1, m); return [m.ready, sizes];
});
await step("speed test", () => call("speed_test", { diskId: one }));
await step("health", () => call("smart_info", { diskId: one }));
await step("test in a virtual PC without QEMU", () => refused("test_boot", { diskId: one }, /QEMU_MISSING/));

// Backup
const dirs = [["Photos"], ["Documents"], ["Other"]];
await step("backup: set up", async () => { await call("backup_setup", { diskId: one, layout: "kind", dirs }); return call("backup_state", { diskId: one }); });
const at = async () => (await call("backup_state", { diskId: one })).path;
await step("backup: run", async () => { const r = await call("backup_run", { diskId: one, items: [{ from: src, to: ["Other"] }, { from: src + "\\photo.png", to: ["Photos"] }] }); need(r.copied === 5 && !r.failed.length, r); return r; });
await step("backup: run again copies nothing", async () => { const r = await call("backup_run", { diskId: one, items: [{ from: src, to: ["Other"] }] }); need(r.copied === 0 && r.same === 4, r); });
await step("backup: folder, name, move, delete", async () => { await call("backup_mkdir", { diskId: one, at: ["Other"], name: "New" }); await call("backup_rename", { diskId: one, at: ["Other", "New"], name: "Newer" }); await call("backup_move", { diskId: one, items: [["Photos", "photo.png"]], to: ["Other", "Newer"] }); const d = await at(); need(fs.existsSync(d + "\\Other\\Newer\\photo.png"), "not moved"); await call("backup_delete", { diskId: one, items: [["Other", "Newer"]] }); need(!fs.existsSync(d + "\\Other\\Newer"), "still there"); });
await step("backup: outside the folder is refused", () => refused("backup_delete", { diskId: one, items: [["..", "..", "Tools"]] }));
let key; await step("backup: lock", async () => { key = await call("backup_lock_key", { diskId: one, password: "Wachtwoord 1" }); await call("backup_lock_run", { diskId: one, on: true, password: "Wachtwoord 1" }); const d = await at(); const plain = fs.readdirSync(d, { recursive: true }).some((f) => f.endsWith("note é.txt") && fs.readFileSync(d + "\\" + f, "utf8").includes("wörld")); need(!plain, "still readable"); });
await step("backup: shut and open again", async () => { await call("backup_shut", { diskId: one }); need((await call("backup_state", { diskId: one })).lock === "shut", "not shut"); try { need(!await call("backup_unlock", { diskId: one, secret: "wrong", isKey: false }), "wrong password works"); } catch (e) { if (!/not right/.test(e.message)) throw e; } await call("backup_unlock", { diskId: one, secret: "Wachtwoord 1", isKey: false }); need((await call("backup_state", { diskId: one })).lock === "open", "not open"); });
await step("backup: new password with the recovery key", async () => { await call("backup_lock_password", { diskId: one, secret: key, isKey: true, password: "Nieuw wachtwoord 2" }); await call("backup_shut", { diskId: one }); await call("backup_unlock", { diskId: one, secret: "Nieuw wachtwoord 2", isKey: false }); });
await step("backup: add while locked", async () => { fs.writeFileSync(src + "\\later.txt", "later"); const r = await call("backup_run", { diskId: one, items: [{ from: src, to: ["Other"] }] }); need(r.copied === 1 && !r.failed.length, r); });
await step("backup: put back", async () => { const l = fs.readdirSync(await at() + "\\Other"), r = await call("backup_restore", { diskId: one, items: l.map((n) => ["Other", n]), name: "Put back" }); need(r.copied === 5 && !r.failed.length, [r, l]); const f = fs.readdirSync(r.folder, { recursive: true }).find((x) => x.endsWith("big.bin")); need(sha(r.folder + "\\" + f) === sha(src + "\\sub\\big.bin"), "contents"); return r; });
await step("backup: lock off", async () => { await call("backup_lock_run", { diskId: one, on: false, password: "Nieuw wachtwoord 2" }); const d = await at(); need(fs.readdirSync(d, { recursive: true }).some((f) => f.endsWith("note é.txt")), "names"); });

// Flashr-Deployer
let pack; await step("Deployer: look at an installer", async () => { pack = await call("deploy_look", { path: work + "\\7z.msi" }); need(/7-Zip/.test(pack.name) && pack.kind === "MSI", pack); return pack; });
await step("Deployer: not an installer", () => refused("deploy_look", { path: src + "\\note é.txt" }));
await step("Deployer: try it here", async () => { const r = await call("deploy_try", { path: work + "\\7z.msi", pack }); need(r.ok, r); return r; });
await step("Deployer: add and keep", async () => { const a = await call("deploy_add", { path: work + "\\7z.msi", pack }); const d = await call("deploy_load"); await call("deploy_save", { state: { ...d, list: [a] } }); need((await call("deploy_load")).list.length === 1, "not kept"); });
await step("Deployer: programs of this PC", async () => { const r = await call("deploy_installed"); need(r.names.length > 3, r); return `${r.names.length} names, ${r.ids.length} known`; });
await step("Deployer: on the stick", async () => { const r = await call("deploy_put", { diskId: one, on: true, texts: {} }); need(!r.length, r); return call("deploy_status", { diskId: one, texts: {} }); });
await step("Deployer: off the stick", async () => { await call("deploy_put", { diskId: one, on: false, texts: {} }); need(await call("deploy_status", { diskId: one, texts: {} }) === "", "still there"); const d = await call("deploy_load"); await call("deploy_save", { state: { ...d, list: [] } }); });

// A second stick
await step("copy a stick", async () => { await build(two, { cloneFrom: one, job: "clone", filesystem: "exfat", gpt: false, secureBoot: false }); const a = (await call("installed_items", { diskId: one })).sort(), c = (await call("installed_items", { diskId: two })).sort(); need(a.join() === c.join(), [a, c]); return c; });
for (const [fsys, gpt] of [["ntfs", true], ["fat32", false], ["exfat", false]]) await step(`empty a stick: ${fsys}`, async () => { await call("wipe_disk", { diskId: two, filesystem: fsys, label: "PLAIN", gpt, passes: 0 }); const d = await disk(two); need(!d.hasEngine && d.filesystem?.toLowerCase() === fsys, d); });
await step("really wipe a stick", async () => { await call("wipe_disk", { diskId: two, filesystem: "exfat", label: "PLAIN", gpt: false, passes: 1 }); need((await disk(two)).mount, "no letter"); });
await step("real size of a stick", async () => { const r = await call("capacity_test", { diskId: two }); need(!r.badBytes && r.okBytes === r.testedBytes && r.testedBytes > 1e9, r); return r; });
await step("stop a check", async () => { const run = call("capacity_test", { diskId: two }).then((r) => r.cancelled, (e) => e.message); await wait(1500); const t = Date.now(); await call("cancel_check"); const r = await run; const left = fs.readdirSync((await disk(two)).mount).filter((f) => /captest/.test(f)); need(!left.length, left); return `${r} in ${Date.now() - t} ms`; });
await step("make a stick without emptying it", async () => { const m = (await disk(two)).mount; fs.writeFileSync(m + "mine.txt", "stay"); try { await build(two, { mode: "keep", itemIds: ["memtest86plus"], filesystem: "exfat", gpt: false }); } catch (e) { const d = await disk(two); need(d.mount && fs.readFileSync(d.mount + "mine.txt", "utf8") === "stay", "file lost, " + e.message); return "refused, file still there: " + e.message; } const d = await disk(two); need(d.hasEngine && fs.readFileSync(d.mount + "mine.txt", "utf8") === "stay", d); });
await step("download once for more sticks", async () => { const r = await call("prefetch", { ids: ["memtest86plus", "supergrub2"], windows: [], keep: false, job: "wizard" }); need(!r.failed.length, r); await build(two, { itemIds: ["memtest86plus", "supergrub2"], fromDir: r.dir, filesystem: "exfat", gpt: false }); await call("prefetch_clean"); need(!fs.existsSync(r.dir) || !fs.readdirSync(r.dir).length, "left on the PC"); const l = await call("installed_items", { diskId: two }); need(l.length === 2, l); });
await step("make a FAT32 stick", async () => { await build(two, { itemIds: ["memtest86plus"], filesystem: "fat32", gpt: false }); need((await disk(two)).filesystem === "FAT32", "other"); });

// FlashrNet on this PC
const win = [], net = { diskId: one, whole: false, win };
let offers = [], nic; await step("FlashrNet: cards", async () => { const l = await call("nb_interfaces"); nic = l.find((x) => !x.direct) ?? l[0]; need(nic, l); return l; });
await step("FlashrNet: list", async () => { offers = await call("nb_items", net); need(offers.length >= 4, offers); return offers.length; });
await step("FlashrNet: whole catalog", async () => (await call("nb_items", { ...net, whole: true })).length);
const start = () => call("nb_start", { opts: { ip: nic.ip, iface: nic.name, direct: false, port: 8080, keys: offers.map((o) => o.key), defaultKey: null, timeout: 10, macs: [], firewall: true, diskId: one, whole: false, offline: false, notify: { boot: true, dl: true, stuck: true }, win, menu: {}, stopAfter: 0 } });
const state = async (want, s = 40) => { let v; for (let i = 0; i < s * 4; i++) { v = await call("nb_state"); if (v.running === want && !v.starting) return v; await wait(250); } throw new Error(JSON.stringify(v).slice(0, 600)); };
await step("FlashrNet: start", async () => { await start(); return (await state(true)).running; });
await step("FlashrNet: menu for a PC", async () => { let t = ""; for (let i = 0; i < 40; i++) { t = await (await fetch(`http://${nic.ip}:8080/menu.ipxe`)).text(); if (/GParted/.test(t)) break; await wait(500); } need(/GParted/.test(t), t.slice(0, 300)); const r = await fetch(`http://${nic.ip}:8080/f/${offers.findIndex((o) => /GParted/.test(o.name))}.iso`, { headers: { Range: "bytes=32769-32773" } }); need((await r.text()) === "CD001", "contents"); });
await step("FlashrNet: change while running", async () => { await call("nb_menu", { menu: { banner: "Hello there", paused: false } }); await wait(500); });
await step("FlashrNet: health", () => call("nb_health", { port: 8080 }));
await step("FlashrNet: stop after a time", async () => { await call("nb_stop_after", { mins: 30 }); await call("nb_stop_after", { mins: 0 }); });
await step("FlashrNet: stop", async () => { await call("nb_stop"); await state(false); });
await step("FlashrNet: again", async () => { await start(); await state(true); await call("nb_stop"); await state(false); });
await step("FlashrNet: history", async () => { const l = await call("nb_stats"); const f = await call("nb_stats_export"); await call("nb_stats_clear"); need(!(await call("nb_stats")).length, "still there"); return [l.length, f]; });
await step("FlashrNet: clean up", () => call("nb_clean"));

await step("eject", () => call("eject_disk", { diskId: two }));
console.log("slowest:", times.sort((x, y) => y[1] - x[1]).slice(0, 25).map(([n, t]) => `${n} ${t}`).join(", "));
console.log("errors on the page", errors.length, [...new Set(errors)].slice(0, 8)); console.log(bad ? `FAIL ${bad} of ${times.length + bad}` : `ok   ${times.length} functions`); process.exit(bad ? 1 : 0);
