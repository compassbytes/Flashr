//! Wat staat er op deze laptop? Vergelijkt de programma's die Windows kent met de lijst van Microsoft (winget):
//! staat het er, welke versie, en is er een nieuwere. Wat we niet zeker weten, noemen we niet "verouderd".
use crate::winget::Plan;
use serde::{Deserialize, Serialize};

/// Eén programma zoals Windows het kent: naam van de sleutel (of van het Store-pakket), naam en versie.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Inst { pub key: String, pub name: String, pub version: String }

/// Zo zette Flashr het erop: waar het staat, welke versie Windows toen noemde, en welke versie dat in de lijst was.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Mark { pub key: String, pub version: String, pub package: String }

/// Stand van één programma, voor de beheerder en voor het venster.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Has {
    pub id: String, pub name: String,
    /// Versie op de laptop, en de nieuwste als die anders is.
    pub version: String, pub newest: String,
    /// ok, old (er is een nieuwere), gone (weggehaald), failed (met de reden in `why`)
    pub state: String, pub why: String,
    /// Via Flashr gezet of door de beheerder gestuurd.
    pub mine: bool,
}

/// "7-Zip 25.01 (x64)" en "7-Zip" zijn hetzelfde programma.
fn plain(name: &str) -> String {
    let mut out = String::new(); let mut deep = 0;
    for c in name.to_lowercase().chars() { match c { '(' | '[' => deep += 1, ')' | ']' => deep -= 1, _ if deep <= 0 => out.push(c), _ => {} } }
    let version = |w: &str| { let w = w.strip_prefix('v').unwrap_or(w); w.starts_with(|c: char| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_digit() || ".,".contains(c)) };
    out.split(|c: char| c.is_whitespace() || "®™".contains(c)).filter(|w| !w.is_empty() && *w != "-" && !version(w) && !["x64", "x86", "64-bit", "32-bit", "version"].contains(w)).collect::<Vec<_>>().join(" ")
}

/// Cijfers van een versie. None als er letters in staan: dan valt er niets te vergelijken.
fn digits(v: &str) -> Option<Vec<u64>> {
    let v = v.trim().trim_start_matches(['v', 'V']); let v = v.split(['-', '+', ' ']).next()?;
    let mut d = v.split('.').map(|x| x.parse().ok()).collect::<Option<Vec<u64>>>()?;
    while d.len() > 1 && d.last() == Some(&0) { d.pop(); }
    Some(d)
}
fn older(a: &str, b: &str) -> bool { matches!((digits(a), digits(b)), (Some(a), Some(b)) if a < b) }

pub fn find<'a>(all: &'a [Inst], p: &Plan, mark: Option<&Mark>) -> Option<&'a Inst> {
    all.iter().find(|i| p.products.iter().any(|k| k.eq_ignore_ascii_case(&i.key)))
        .or_else(|| mark.and_then(|m| all.iter().find(|i| !m.key.is_empty() && i.key.eq_ignore_ascii_case(&m.key))))
        .or_else(|| all.iter().find(|i| p.titles.iter().any(|t| t.eq_ignore_ascii_case(&i.name))))
        .or_else(|| { let want = plain(&p.name); all.iter().find(|i| !want.is_empty() && plain(&i.name) == want) })
}

/// Is er een nieuwere? Veel makers noemen in Windows een ander versienummer dan in de lijst; dan telt wat er bij het installeren stond.
pub fn is_old(i: &Inst, p: &Plan, mark: Option<&Mark>) -> bool {
    match mark.filter(|m| m.version == i.version && !m.package.is_empty()) {
        Some(m) => older(&m.package, &p.version),
        None => older(&i.version, if p.shown.is_empty() { &p.version } else { &p.shown }),
    }
}

/// Wat erbij kwam of veranderde door een installatie.
pub fn changed<'a>(before: &[Inst], after: &'a [Inst]) -> Option<&'a Inst> { after.iter().find(|i| !before.contains(i)) }

fn read(text: &str) -> Vec<Inst> {
    text.lines().filter_map(|l| { let mut c = l.split('\t').map(|x| x.trim().to_string()); Some(Inst { key: c.next()?, name: c.next().filter(|n| !n.is_empty())?, version: c.next().unwrap_or_default() }) }).collect()
}

/// Alles wat Windows kent, ook wat een aangemelde gebruiker alleen voor zichzelf zette.
#[cfg(windows)]
pub async fn installed() -> Result<Vec<Inst>, String> {
    const ALL: &str = r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'; $ProgressPreference='SilentlyContinue'
$u='Microsoft\Windows\CurrentVersion\Uninstall\*'
@("HKLM:\Software\$u","HKLM:\Software\WOW6432Node\$u") + @(Get-ChildItem Registry::HKEY_USERS | Where-Object Name -match 'S-1-5-21-[\d-]+$' | ForEach-Object { "Registry::$($_.Name)\Software\$u" }) | ForEach-Object { Get-ItemProperty $_ } |
 Where-Object { $_.DisplayName } | ForEach-Object { "$($_.PSChildName)`t$("$($_.DisplayName)" -replace '\s+',' ')`t$($_.DisplayVersion)" }
Get-AppxPackage -AllUsers | ForEach-Object { "$($_.PackageFamilyName)`t$($_.Name)`t$($_.Version)" }
Get-AppxProvisionedPackage -Online | ForEach-Object { $p=$_.PackageName -split '_'; "$($p[0])_$($p[-1])`t$($_.DisplayName)`t$($_.Version)" }
exit 0"#;
    crate::util::powershell_for(ALL, 120).await.map(|t| read(&t))
}
/// Alleen voor de test: wat er in dit bestand staat.
#[cfg(not(windows))]
pub async fn installed() -> Result<Vec<Inst>, String> { Ok(std::env::var_os("FLASHR_CLIENT_DIR").and_then(|d| std::fs::read_to_string(std::path::Path::new(&d).join("installed.txt")).ok()).map(|t| read(&t)).unwrap_or_default()) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recognises_what_is_there() {
        let all = read("{23170F69}\t7-Zip 25.01 (x64)\t25.01\r\nGitHub Desktop\tGitHub Desktop\t3.4\r\nGit_is1\tGit\t2.52.0\r\nVendor.App_abc\tVendor.App\t1.2.0.0\nbad\n");
        assert_eq!(all.len(), 4);
        let p = |name: &str, version: &str| Plan { name: name.into(), version: version.into(), ..Default::default() };
        assert_eq!(find(&all, &p("7-Zip", "25.01"), None).unwrap().version, "25.01");
        assert_eq!(find(&all, &p("Git", "2.53.0"), None).unwrap().key, "Git_is1");
        assert!(find(&all, &p("GitHub CLI", "1"), None).is_none() && find(&all, &p("", "1"), None).is_none());
        assert!(find(&all, &Plan { products: vec!["vendor.app_ABC".into()], ..p("Other", "1") }, None).is_some());
        let git = find(&all, &p("Git", "1"), None).unwrap();
        assert!(is_old(git, &p("Git", "2.53.0"), None) && !is_old(git, &p("Git", "2.52"), None) && !is_old(git, &p("Git", "abc"), None));
        // Een ander versienummer in Windows dan in de lijst: dan telt wat Flashr erbij schreef
        let m = Mark { key: "Git_is1".into(), version: "2.52.0".into(), package: "9.0".into() };
        assert!(!is_old(git, &p("Git", "9.0"), Some(&m)) && is_old(git, &p("Git", "9.1"), Some(&m)));
        assert_eq!(changed(&all[..3], &all).unwrap().key, "Vendor.App_abc"); assert!(changed(&all, &all).is_none());
    }
}
