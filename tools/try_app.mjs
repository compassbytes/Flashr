// Opens the pages of the running Windows app through WebView2 and reports what does not work.
import { chromium } from "playwright-core";
let b;
for (let i = 0; i < 90 && !b; i++) { b = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => null); if (!b) await new Promise((r) => setTimeout(r, 1000)); }
if (!b) { console.log("FAIL no screen"); process.exit(1); }
const find = () => b.contexts().flatMap((c) => c.pages()).find((p) => !p.url().includes("splash") && p.url().includes("tauri"));
let p; for (let i = 0; i < 30 && !p; i++) { p = find(); if (!p) await new Promise((r) => setTimeout(r, 1000)); }
const errors = []; p.on("pageerror", (e) => errors.push(e.message)); p.on("console", (m) => m.type() === "error" && errors.push(m.text())); p.setDefaultTimeout(8000);
await p.waitForTimeout(12000);
console.log("engine", await p.evaluate(() => navigator.userAgent));
let bad = 0;
const step = async (name, f) => { try { console.log("ok  ", name, (await f()) ?? ""); } catch (e) { bad++; console.log("FAIL", name, String(e).replace(/\u001b\[\d+m/g, "").split("\n").slice(0, 25).join(" | ").slice(0, 1500)); } };
// The last two are the language list and light or dark
const nav = p.locator(".nav-btn"), n = await nav.count() - 2;
await step("start screen", async () => (await p.locator("h1").first().innerText()).replace(/\n/g, " "));
for (let i = 0; i < n; i++) await step("page " + (i + 1), async () => { await nav.nth(i).click(); await p.waitForTimeout(700); return (await p.locator("h1, h2").first().innerText()).replace(/\n/g, " "); });
await step("Backup shows files of this PC", async () => { await nav.nth(4).click(); await p.waitForTimeout(1500); const places = await p.locator(".fx-place").allInnerTexts(); if (places.length < 3) throw new Error("no places"); await p.locator(".fx-place").last().click(); await p.waitForTimeout(1200); const k = await p.locator(".fx-item").count(); if (!k) throw new Error("no files"); return `${places.length} places, ${k} items on the drive`; });
await step("FlashrNet lists", async () => { await nav.nth(3).click(); await p.waitForTimeout(2500); await p.locator(".fn-tabs button").last().click(); await p.locator(".fn-admin nav button").filter({ hasText: "Network" }).first().click(); await p.locator(".sel:not(:disabled)").nth(1).click(); await p.locator(".sel-list [role=option]").first().waitFor({ timeout: 15000 }).catch(() => {}); const k = await p.locator(".sel-list [role=option]").count(); await p.keyboard.press("Escape"); const left = await p.locator(".sel-list").count(); if (!k || left) throw new Error(`${k} choices, ${left} still open, ${await p.locator(".sel").count()} lists: ` + (await p.locator("main, .main, body").first().innerText()).slice(0, 500)); return `${k} network cards`; });
const deployer = async () => { await nav.nth(2).click(); await p.waitForTimeout(800); await p.evaluate(() => window.dispatchEvent(new Event("flashr-programs"))); await p.waitForSelector(".wh-tabs"); };
await step("Deployer finds the programs of this PC", async () => { await deployer(); await p.locator(".wa-find .btn").first().click(); await p.waitForSelector(".wh-found, .wh-dialog .warn", { timeout: 60000 }); const found = await p.locator(".wh-found b").allInnerTexts(), all = (await p.locator(".wh-dialog").innerText()).replace(/\n/g, " ").slice(0, 900); if (found.length < 3) throw new Error(all); await p.locator(".wh-dialog .btn.primary").click(); return all; });
await step("Deployer keeps a setup after a restart", async () => {
  await p.locator(".wh-mine").click(); await p.locator(".wh-keep input").fill("Proef"); await p.locator(".wh-keep button").click(); await p.waitForTimeout(800);
  await p.reload(); await p.waitForTimeout(12000); await deployer(); const tabs = (await p.locator(".wh-tabs").innerText()).replace(/\n/g, " "); if (!/^\D*[1-9]/.test(tabs)) throw new Error("choice lost: " + tabs); await p.locator(".wh-mine").click(); const kept = (await p.locator(".wh-kept").innerText()).replace(/\n/g, " ");
  if (!kept.includes("Proef")) throw new Error(kept); await p.locator(".wh-kept .x").first().click(); await p.locator(".wh-dialog .dialog-actions .btn").first().click(); return tabs + " | " + kept; });
await step("dark look", async () => { await p.evaluate(() => document.documentElement.dataset.theme); });
await p.screenshot({ path: "screen.png" }).catch(() => {});
console.log("errors", errors.length, errors.slice(0, 5)); process.exit(bad ? 1 : 0);
