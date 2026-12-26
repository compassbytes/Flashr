/** Wat er in de bestandsnaam van een Windows-ISO van Microsoft staat:
 *  Win11_25H2_Dutch_x64.iso, of (sinds 26H2) Windows11_Client_x64_nl-nl_26300_9457.iso. */
export const winNumber = (f: string) => f.match(/win(?:dows)?[ _-]?(1[01])/i)?.[1] ?? null;

/** Windows 10 of 11: hoort op de stick bij Windows en niet bij de eigen bestanden. */
export const isWinIso = (f: string) => /^win(dows)?[ _-]?1[01].*\.iso$/i.test(f);

/** Taal zoals Microsoft hem in de lijst noemt, bv. Dutch of English International. */
export function winLang(f: string): string | null {
  const code = f.match(/_([a-z]{2,3}-(?:[a-z]{4}-)?[a-z]{2})_/i)?.[1].toLowerCase();
  if (!code) return f.match(/^win1[01]_[^_]+_([a-z_]+?)_x64/i)?.[1].replace(/_/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2") ?? null;
  const special: Record<string, string> = { "en-gb": "English International", "pt-br": "Brazilian Portuguese", "es-mx": "Spanish (Mexico)", "fr-ca": "French Canadian", "zh-cn": "Chinese (Simplified)", "zh-tw": "Chinese (Traditional)", "nb-no": "Norwegian", "sr-latn-rs": "Serbian Latin" };
  try { return special[code] ?? new Intl.DisplayNames("en", { type: "language" }).of(code.split("-")[0]) ?? null; } catch { return null; }
}
