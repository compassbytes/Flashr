// Flashr-Deployer: installs the chosen programs on a new PC after Windows, with one friendly window.
//   prepare  during Windows Setup (SYSTEM): puts itself on the PC and starts with the first sign-in
//   late     at the first sign-in, for when the step above could not run
//   run      the window itself; continues where it was after a restart
// Settings and texts come from deploy.ini next to the program (values start with |). Built with tools/deploy/build.sh.
#define _WIN32_WINNT 0x0A00
#include <math.h>
#include <stdio.h>
#include <string>
#include <vector>
#include <windows.h>
#include <objidl.h>
#define min(a, b) ((a) < (b) ? (a) : (b))
#define max(a, b) ((a) > (b) ? (a) : (b))
#include <gdiplus.h>
#include <shlobj.h>
#include <shlwapi.h>
#include <shellapi.h>
#include <lmcons.h>
#include "throw.h"
using namespace Gdiplus;
typedef std::wstring S;

static const wchar_t *TASK = L"Flashr Deployer", *STICK = L"ventoy\\windows\\deploy\\";
static S home, base; // where it lives on the PC, where the packages are now
static HWND win;

struct Pack { S id, name, file, kind, args, found, codes; bool user, restart; int state, tries; double since; Bitmap *logo; }; // state: 0 waiting, 1 busy, 2 done, 3 failed
static std::vector<Pack> packs;
static volatile int phase = 0; // 0 hello, 1 looking for the stick, 2 copying, 3 installing, 4 done
static volatile int now = -1, again = 0; static volatile bool restart, takeOut; static volatile double copied;
static bool doCopy, doReboot;

static double clock_() { static LARGE_INTEGER f; LARGE_INTEGER t; if (!f.QuadPart) QueryPerformanceFrequency(&f); QueryPerformanceCounter(&t); return (double)t.QuadPart / f.QuadPart; }
static bool there(const S &p) { return GetFileAttributesW(p.c_str()) != INVALID_FILE_ATTRIBUTES; }
static S expand(const S &s) { wchar_t b[2048]; DWORD n = ExpandEnvironmentStringsW(s.c_str(), b, 2048); return n && n <= 2048 ? S(b) : s; }
static S num(long long n) { return std::to_wstring(n); }
static void swap(S &s, const wchar_t *a, const S &b) { size_t i = s.find(a); if (i != S::npos) s.replace(i, wcslen(a), b); }

static void say(const S &t) {
  HANDLE f = CreateFileW((home + L"log.txt").c_str(), FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_ALWAYS, 0, NULL); if (f == INVALID_HANDLE_VALUE) return;
  SYSTEMTIME n; GetLocalTime(&n); wchar_t h[40]; swprintf(h, 40, L"%04d-%02d-%02d %02d:%02d:%02d  ", n.wYear, n.wMonth, n.wDay, n.wHour, n.wMinute, n.wSecond);
  S l = h + t + L"\r\n"; char b[8192]; int k = WideCharToMultiByte(CP_UTF8, 0, l.c_str(), (int)l.size(), b, sizeof b, NULL, NULL); DWORD w; WriteFile(f, b, k, &w, NULL); CloseHandle(f);
}
static S value(const wchar_t *part, const wchar_t *key, const S &file) {
  wchar_t b[4096]; GetPrivateProfileStringW(part, key, L"", b, 4096, file.c_str()); return b[0] == L'|' ? S(b + 1) : S(b);
}
static S text(const wchar_t *key) { return value(L"text", key, home + L"deploy.ini"); }

/// How many programs Windows says are installed.
static DWORD listed() {
  const wchar_t *k = L"SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall"; DWORD all = 0; HKEY h;
  struct { HKEY root; REGSAM view; } at[] = { { HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY }, { HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY }, { HKEY_CURRENT_USER, 0 } };
  for (auto &x : at) if (!RegOpenKeyExW(x.root, k, 0, KEY_READ | x.view, &h)) { DWORD n = 0; RegQueryInfoKeyW(h, NULL, NULL, NULL, &n, NULL, NULL, NULL, NULL, NULL, NULL, NULL); all += n; RegCloseKey(h); }
  return all;
}
/// Bytes written on the whole PC: some installers leave the work to a service.
static ULONGLONG written() {
  static auto ask = (LONG (WINAPI *)(int, void *, ULONG, ULONG *))(void *)GetProcAddress(GetModuleHandleW(L"ntdll.dll"), "NtQuerySystemInformation");
  ULONGLONG b[128] = {}; ULONG n; return ask && ask(2, b, sizeof b, &n) >= 0 ? b[2] : 0;
}
static bool msi() { HANDLE m = OpenMutexW(SYNCHRONIZE, FALSE, L"Global\\_MSIExecute"); if (m) { CloseHandle(m); return true; } return GetLastError() == ERROR_ACCESS_DENIED; }

/// Runs a program and waits. Returns its exit code, -1 when it did not start, -2 when it took too long or nothing happened any more (a question on the screen).
static DWORD run(S line, const S &dir, bool hidden, DWORD minutes, HANDLE as = NULL) {
  STARTUPINFOW s = { sizeof s }; PROCESS_INFORMATION p = {}; if (hidden) { s.dwFlags = STARTF_USESHOWWINDOW; s.wShowWindow = SW_HIDE; }
  std::vector<wchar_t> l(line.begin(), line.end()); l.push_back(0); const wchar_t *d = dir.empty() ? NULL : dir.c_str(); BOOL ok; DWORD before = hidden ? 0 : listed();
  if (as) { wchar_t desk[] = L"winsta0\\default"; s.lpDesktop = desk; ok = CreateProcessWithTokenW(as, LOGON_WITH_PROFILE, NULL, l.data(), CREATE_SUSPENDED, NULL, d, &s, &p); }
  else ok = CreateProcessW(NULL, l.data(), NULL, NULL, FALSE, CREATE_SUSPENDED | (hidden ? CREATE_NO_WINDOW : 0), NULL, d, &s, &p);
  if (!ok) { say(L"  not started, Windows error " + num(GetLastError())); return (DWORD)-1; }
  HANDLE job = CreateJobObjectW(NULL, NULL); bool in = job && AssignProcessToJobObject(job, p.hProcess);
  ResumeThread(p.hThread); CloseHandle(p.hThread); DWORD c = (DWORD)-2, quiet = 0; LONGLONG cpu = 0; ULONGLONG io = 0, disk = written();
  for (DWORD m = 0; m < minutes; m++) {
    if (WaitForSingleObject(p.hProcess, 60000) == WAIT_OBJECT_0) { GetExitCodeProcess(p.hProcess, &c); break; }
    JOBOBJECT_BASIC_AND_IO_ACCOUNTING_INFORMATION j = {}; if (hidden || !in || !QueryInformationJobObject(job, JobObjectBasicAndIoAccountingInformation, &j, sizeof j, NULL)) continue;
    LONGLONG u = j.BasicInfo.TotalUserTime.QuadPart + j.BasicInfo.TotalKernelTime.QuadPart; ULONGLONG i = j.IoInfo.ReadTransferCount + j.IoInfo.WriteTransferCount + j.IoInfo.OtherTransferCount, w = written();
    bool still = u - cpu < 15000000 && i - io < 512 * 1024 && w - disk < 20 * 1024 * 1024 && !msi(); cpu = u; io = i; disk = w; quiet = still ? quiet + 1 : 0;
    if (quiet < 5) continue;
    // Installed, but the installer waits for the program it opened: leave that open
    if (listed() > before) { say(L"  installed, still open"); c = 0; } else say(L"  nothing happened for 5 minutes");
    break;
  }
  if (c == (DWORD)-2) { if (in) TerminateJobObject(job, 1); else if (!hidden) run(L"taskkill.exe /T /F /PID " + num(p.dwProcessId), L"", true, 1); else TerminateProcess(p.hProcess, 1); }
  if (job) CloseHandle(job);
  CloseHandle(p.hProcess); return c;
}
static S quoted(const S &s) { return L"\"" + s + L"\""; }

static bool put(const S &file, const void *b, DWORD n) { HANDLE f = CreateFileW(file.c_str(), GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL); if (f == INVALID_HANDLE_VALUE) return false; DWORD w = 0; WriteFile(f, b, n, &w, NULL); CloseHandle(f); return w == n; }
static void erase(const S &d) { S p = d; while (!p.empty() && p.back() == L'\\') p.pop_back(); if (!there(p)) return; run(L"cmd.exe /d /c rd /s /q " + quoted(p), L"", true, 10); }

/// What cannot go now goes at the next restart.
static void later(const S &d) { WIN32_FIND_DATAW f; HANDLE h = FindFirstFileW((d + L"\\*").c_str(), &f); if (h == INVALID_HANDLE_VALUE) return; do { if (!wcscmp(f.cFileName, L".") || !wcscmp(f.cFileName, L"..")) continue; S x = d + L"\\" + f.cFileName; if (f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) later(x); else MoveFileExW(x.c_str(), NULL, MOVEFILE_DELAY_UNTIL_REBOOT); } while (FindNextFileW(h, &f)); FindClose(h); MoveFileExW(d.c_str(), NULL, MOVEFILE_DELAY_UNTIL_REBOOT); }

static S here() { wchar_t b[MAX_PATH]; GetModuleFileNameW(NULL, b, MAX_PATH); S s = b; return s.substr(0, s.rfind(L'\\') + 1); }

/// The stick with the packages, wherever Windows put it.
static S stick() {
  if (there(here() + L"packages")) return here();
  wchar_t l[300]; GetLogicalDriveStringsW(300, l); for (wchar_t *d = l; *d; d += wcslen(d) + 1) { if (GetDriveTypeW(d) == DRIVE_REMOTE) continue; S p = S(d) + STICK; if (there(p + L"deploy.ini") && there(p + L"packages")) return p; }
  return L"";
}

// ---------- Setting itself up ----------

static void place() {
  S from = here(); CreateDirectoryW(home.c_str(), NULL);
  if (_wcsicmp(from.c_str(), home.c_str())) {
    // Only administrators may change what runs here with full rights
    run(L"icacls.exe " + quoted(home.substr(0, home.size() - 1)) + L" /inheritance:r /grant *S-1-5-32-544:(OI)(CI)F *S-1-5-18:(OI)(CI)F *S-1-5-32-545:(OI)(CI)RX", L"", true, 2);
    CopyFileW((from + L"flashr-deployer.exe").c_str(), (home + L"flashr-deployer.exe").c_str(), FALSE); CopyFileW((from + L"deploy.ini").c_str(), (home + L"deploy.ini").c_str(), FALSE);
  }
  S x = L"<?xml version=\"1.0\" encoding=\"UTF-16\"?>\r\n<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\"><Triggers><LogonTrigger><Enabled>true</Enabled></LogonTrigger></Triggers>"
    L"<Principals><Principal id=\"A\"><GroupId>S-1-5-32-544</GroupId><RunLevel>HighestAvailable</RunLevel></Principal></Principals>"
    L"<Settings><MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>"
    L"<Actions Context=\"A\"><Exec><Command>" + quoted(home + L"flashr-deployer.exe") + L"</Command><Arguments>run</Arguments></Exec></Actions></Task>";
  S f = home + L"task.xml"; x.insert(0, 1, 0xfeff); put(f, x.data(), (DWORD)x.size() * 2);
  DWORD c = run(L"schtasks.exe /create /f /tn " + quoted(TASK) + L" /xml " + quoted(f), L"", true, 3); DeleteFileW(f.c_str()); say(L"start with the next sign-in: " + num((int)c));
}

static bool setup_user() { wchar_t u[UNLEN + 1]; DWORD n = UNLEN + 1; return GetUserNameW(u, &n) && (!_wcsnicmp(u, L"defaultuser", 11) || !_wcsicmp(u, L"SYSTEM")); }

// ---------- Copying ----------

static unsigned long long total_, done_;
static void weigh(const S &d) { WIN32_FIND_DATAW f; HANDLE h = FindFirstFileW((d + L"\\*").c_str(), &f); if (h == INVALID_HANDLE_VALUE) return; do { if (!wcscmp(f.cFileName, L".") || !wcscmp(f.cFileName, L"..")) continue; if (f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) weigh(d + L"\\" + f.cFileName); else total_ += (unsigned long long)f.nFileSizeHigh << 32 | f.nFileSizeLow; } while (FindNextFileW(h, &f)); FindClose(h); }
static DWORD CALLBACK step(LARGE_INTEGER, LARGE_INTEGER t, LARGE_INTEGER, LARGE_INTEGER, DWORD, DWORD, HANDLE, HANDLE, LPVOID) { copied = total_ ? (double)(done_ + t.QuadPart) / total_ : 1; return PROGRESS_CONTINUE; }
static bool copy(const S &a, const S &b) {
  CreateDirectoryW(b.c_str(), NULL); WIN32_FIND_DATAW f; HANDLE h = FindFirstFileW((a + L"\\*").c_str(), &f); if (h == INVALID_HANDLE_VALUE) return false; bool ok = true;
  do {
    if (!wcscmp(f.cFileName, L".") || !wcscmp(f.cFileName, L"..")) continue;
    S x = a + L"\\" + f.cFileName, y = b + L"\\" + f.cFileName;
    if (f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) { ok = copy(x, y) && ok; continue; }
    unsigned long long n = (unsigned long long)f.nFileSizeHigh << 32 | f.nFileSizeLow; WIN32_FILE_ATTRIBUTE_DATA d;
    bool same = GetFileAttributesExW(y.c_str(), GetFileExInfoStandard, &d) && ((unsigned long long)d.nFileSizeHigh << 32 | d.nFileSizeLow) == n && !CompareFileTime(&d.ftLastWriteTime, &f.ftLastWriteTime);
    if (!same && !CopyFileExW(x.c_str(), y.c_str(), step, NULL, NULL, 0)) { say(L"copy failed: " + x + L", Windows error " + num(GetLastError())); ok = false; }
    done_ += n; copied = total_ ? (double)done_ / total_ : 1;
  } while (ok && FindNextFileW(h, &f));
  FindClose(h); return ok;
}

// ---------- Installing ----------

/// The rights of the signed-in user without administrator, for programs that refuse to install with them.
static HANDLE plain() {
  HWND s = GetShellWindow(); DWORD id = 0; if (!s) return NULL; GetWindowThreadProcessId(s, &id);
  HANDLE p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, id), t = NULL, n = NULL; if (!p) return NULL;
  if (OpenProcessToken(p, TOKEN_DUPLICATE | TOKEN_QUERY, &t)) { DuplicateTokenEx(t, MAXIMUM_ALLOWED, NULL, SecurityImpersonation, TokenPrimary, &n); CloseHandle(t); } CloseHandle(p); return n;
}

static DWORD portable(const Pack &p, const S &dir) {
  S n; for (wchar_t c : p.name) n += wcschr(L"\\/:*?\"<>|", c) ? L'-' : c; while (!n.empty() && (n.back() == L'.' || n.back() == L' ')) n.pop_back(); if (n.empty()) return 1;
  S to = expand(L"%ProgramW6432%\\") + n; if (!copy(dir, to)) return 1;
  S exe = to + L"\\" + p.file;
  if (p.args == L"console") {
    // Commands: findable from every prompt
    S d = exe.substr(0, exe.rfind(L'\\')); HKEY k; if (RegOpenKeyExW(HKEY_LOCAL_MACHINE, L"SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", 0, KEY_READ | KEY_WRITE, &k)) return 1;
    DWORD z = 0, t = REG_EXPAND_SZ; RegQueryValueExW(k, L"Path", NULL, &t, NULL, &z); std::vector<wchar_t> b(z / 2 + 2, 0); LSTATUS e = RegQueryValueExW(k, L"Path", NULL, &t, (BYTE *)b.data(), &z); S path = b.data();
    if (!e && (L";" + path + L";").find(L";" + d + L";") == S::npos) { path += (path.empty() || path.back() == L';' ? L"" : L";") + d; e = RegSetValueExW(k, L"Path", 0, t, (const BYTE *)path.c_str(), (DWORD)(path.size() + 1) * 2); }
    RegCloseKey(k); DWORD_PTR r; SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, (LPARAM)L"Environment", SMTO_ABORTIFHUNG, 3000, &r); return e;
  }
  wchar_t menu[MAX_PATH]; if (FAILED(SHGetFolderPathW(NULL, CSIDL_COMMON_PROGRAMS, NULL, 0, menu))) return 1;
  IShellLinkW *l = NULL; IPersistFile *f = NULL; HRESULT h = CoCreateInstance(CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER, IID_IShellLinkW, (void **)&l);
  if (SUCCEEDED(h)) { l->SetPath(exe.c_str()); l->SetWorkingDirectory(exe.substr(0, exe.rfind(L'\\')).c_str()); h = l->QueryInterface(IID_IPersistFile, (void **)&f); if (SUCCEEDED(h)) { h = f->Save((S(menu) + L"\\" + n + L".lnk").c_str(), TRUE); f->Release(); } l->Release(); }
  return SUCCEEDED(h) ? 0 : 1;
}

/// Store packages: for everyone on this PC, and right away for who is signed in now.
static DWORD store(const S &file, const S &dir) {
  S deps; WIN32_FIND_DATAW f; HANDLE h = FindFirstFileW((dir + L"\\deps\\*").c_str(), &f);
  auto q = [](S s) { S o; for (wchar_t c : s) { if (c == L'\'') o += c; o += c; } return L"'" + o + L"'"; };
  if (h != INVALID_HANDLE_VALUE) { do { if (!(f.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY)) deps += (deps.empty() ? L"" : L",") + q(dir + L"\\deps\\" + f.cFileName); } while (FindNextFileW(h, &f)); FindClose(h); }
  S a = L"$ok=$false; $f=" + q(file) + L"; try{ Add-AppxProvisionedPackage -Online -PackagePath $f -SkipLicense" + (deps.empty() ? L"" : L" -DependencyPackagePath " + deps) + L" -ErrorAction Stop | Out-Null; $ok=$true }catch{ $_ | Out-File -Append -Encoding utf8 $env:FD_LOG };"
    L" try{ Add-AppxPackage -Path $f" + (deps.empty() ? L"" : L" -DependencyPath " + deps) + L" -ErrorAction Stop; $ok=$true }catch{ $_ | Out-File -Append -Encoding utf8 $env:FD_LOG }; if($ok){exit 0}else{exit 1}";
  SetEnvironmentVariableW(L"FD_LOG", (home + L"log.txt").c_str());
  return run(L"powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"" + a + L"\"", L"", true, 20);
}

static bool good(const Pack &p, DWORD c) {
  if (c == 0 || c == 1641 || c == 3010) return true;
  S l = L"," + p.codes + L","; return !p.codes.empty() && (l.find(L"," + num((int)c) + L",") != S::npos || l.find(L"," + num(c) + L",") != S::npos);
}

static bool install(Pack &p, int n) {
  S dir = base + L"packages\\" + p.id, file = dir + L"\\" + p.file; DWORD c; if (!there(file)) { say(p.name + L": the file is missing: " + file); return false; }
  // Hangs? Then the next tries get less time
  DWORD max = n > 1 ? 15 : 45;
  for (int busy = 0;; busy++) {
    if (p.kind == L"MSI") c = run(L"msiexec.exe /i " + quoted(file) + L" " + p.args + L" /l*v " + quoted(home + L"log-" + p.id + L".txt"), dir, false, max);
    else if (p.kind == L"MSIX") c = store(file, dir);
    else if (p.kind == L"Portable") c = portable(p, dir);
    else { HANDLE t = p.user ? plain() : NULL; c = run(quoted(file) + L" " + p.args, dir, false, max, t); if (t) CloseHandle(t); }
    // Another installer is still busy: that does not count as a try
    if (c != 1618 || busy > 40) break;
    Sleep(15000);
  }
  bool ok = good(p, c); say(p.name + L": try " + num(n) + L", result " + num((int)c) + (ok ? L", ok" : L", failed"));
  if (ok && !p.found.empty()) { S f = expand(p.found); for (int i = 0; i < 20 && !there(f); i++) Sleep(1000); if (!there(f)) { say(L"  but this is missing: " + f); ok = false; } }
  if (ok && (c == 1641 || c == 3010 || p.restart)) { restart = true; p.restart = true; }
  return ok;
}

static void remember() { S t; for (auto &p : packs) if (p.state > 1) t += p.id + L"=" + num(p.state) + L"\r\n"; t = L"[done]\r\n" + t + L"restart=" + (restart ? L"1" : L"0") + L"\r\n"; t.insert(0, 1, 0xfeff); put(home + L"state.ini", t.data(), (DWORD)t.size() * 2); }

static DWORD WINAPI work(void *) {
  CoInitializeEx(NULL, COINIT_APARTMENTTHREADED); SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
  S ini = home + L"deploy.ini"; Sleep(3500);
  bool local = there(home + L"copied"); base = home; int left = 0; for (auto &p : packs) left += p.state < 2;
  if (!local && left) {
    phase = 1; S from; while ((from = stick()).empty()) Sleep(1500);
    if (doCopy) {
      ULARGE_INTEGER room; total_ = done_ = 0; weigh(from + L"packages");
      if (GetDiskFreeSpaceExW(home.c_str(), &room, NULL, NULL) && room.QuadPart > total_ + (3ull << 30)) {
        phase = 2; int i = 0; while (!(local = copy(from + L"packages", home + L"packages")) && i++ < 3) { done_ = 0; Sleep(3000); while ((from = stick()).empty()) Sleep(1500); }
        if (local) { put(home + L"copied", "1", 1); say(L"everything is on the PC, the stick may come out"); }
      }
    }
    if (!local) base = from; else takeOut = true;
  } else if (local) takeOut = true;
  phase = 3;
  for (size_t i = 0; i < packs.size(); i++) {
    Pack &p = packs[i]; if (p.state > 1) continue;
    now = (int)i; p.state = 1; bool ok = false;
    for (int n = 1; n <= 4 && !ok; n++) {
      again = n - 1; p.since = clock_(); ok = install(p, n);
      if (!ok && n < 4) { again = n; p.since = clock_(); Sleep(4000); }
    }
    again = 0; p.state = ok ? 2 : 3; remember();
  }
  now = -1; phase = 4; SetThreadExecutionState(ES_CONTINUOUS);
  bool bad = false; for (auto &p : packs) bad |= p.state == 3;
  // Not needed any more; the log stays when something went wrong
  run(L"schtasks.exe /delete /f /tn " + quoted(TASK), L"", true, 2);
  DeleteFileW((home + L"copied").c_str()); if (!bad) for (auto &p : packs) DeleteFileW((home + L"log-" + p.id + L".txt").c_str());
  put(home + L"finished", "1", 1); say(bad ? L"ready, not everything worked" : L"ready");
  // A program that was just installed can still hold its installer
  for (int i = 0; i < 6; i++) { erase(home + L"packages"); if (!there(home + L"packages")) break; Sleep(5000); }
  later(home + L"packages");
  CoUninitialize(); return 0;
}

// ---------- The window ----------

static const float W = 440, H = 590, L0 = 30; // room around it for the shadow
static float zoom = 1; static bool still;
static PrivateFontCollection *fonts; static Bitmap *logo, *flashy[5], *throws, *back; static int overButton = -1;
enum { HAPPY, CHEER, THINK, SAD, WAVE };

static Color rgb(DWORD c, float a = 1) { return Color((BYTE)(a * 255), c >> 16 & 255, c >> 8 & 255, c & 255); }
static void res(int id, void **p, DWORD *n) { HRSRC r = FindResourceW(NULL, MAKEINTRESOURCEW(id), (LPCWSTR)RT_RCDATA); *p = LockResource(LoadResource(NULL, r)); *n = SizeofResource(NULL, r); }
static Bitmap *picture(int id) { void *p; DWORD n; res(id, &p, &n); IStream *s = SHCreateMemStream((BYTE *)p, n); Bitmap *b = Bitmap::FromStream(s); return b; }
static Font *font(int kind, float px) { static struct { int k; float s; Font *f; } c[24]; static int n; for (int i = 0; i < n; i++) if (c[i].k == kind && c[i].s == px) return c[i].f;
  static const wchar_t *fam[] = { L"FD Text", L"FD Strong", L"FD Head" }; Font *f = new Font(fam[kind], px, FontStyleRegular, UnitPixel, fonts); if (f->GetLastStatus() != Ok) f = new Font(L"Segoe UI", px, kind ? FontStyleBold : FontStyleRegular, UnitPixel); if (n < 24) { c[n].k = kind; c[n].s = px; c[n++].f = f; } return f; }
static void shape(GraphicsPath &p, RectF r, float a, float b, float c, float d) {
  p.Reset(); auto k = [&](float x, float y, float q, float s) { if (q > 0) p.AddArc(x, y, q * 2, q * 2, s, 90.f); else p.AddLine(x, y, x, y); };
  k(r.X, r.Y, a, 180); k(r.GetRight() - 2 * b, r.Y, b, 270); k(r.GetRight() - 2 * c, r.GetBottom() - 2 * c, c, 0); k(r.X, r.GetBottom() - 2 * d, d, 90); p.CloseFigure();
}
static void box(Graphics &g, const Brush &b, RectF r, float q) { GraphicsPath p; q = min(q, min(r.Width, r.Height) / 2); shape(p, r, q, q, q, q); g.FillPath(&b, &p); }
static void box(Graphics &g, Color c, RectF r, float q) { SolidBrush b(c); box(g, b, r, q); }
static void words(Graphics &g, const S &t, int kind, float px, Color c, RectF r, int across = 0, bool wrap = false, bool middle = false) {
  StringFormat f(StringFormat::GenericTypographic()); f.SetTrimming(StringTrimmingEllipsisCharacter); f.SetFormatFlags(wrap ? StringFormatFlagsLineLimit : StringFormatFlagsNoWrap);
  f.SetAlignment(across == 0 ? StringAlignmentNear : across == 1 ? StringAlignmentCenter : StringAlignmentFar); f.SetLineAlignment(middle ? StringAlignmentCenter : StringAlignmentNear);
  SolidBrush b(c); g.DrawString(t.c_str(), -1, font(kind, px), r, &f, &b);
}
static float wide(Graphics &g, const S &t, int kind, float px) { RectF o; StringFormat f(StringFormat::GenericTypographic()); g.MeasureString(t.c_str(), -1, font(kind, px), PointF(0, 0), &f, &o); return o.Width; }
static void tick(Graphics &g, Color c, float x, float y, float s, float w) { Pen p(c, w); p.SetStartCap(LineCapRound); p.SetEndCap(LineCapRound); p.SetLineJoin(LineJoinRound); PointF a[] = { { x - s * .5f, y }, { x - s * .12f, y + s * .36f }, { x + s * .5f, y - s * .36f } }; g.DrawLines(&p, a, 3); }
static void letter(Graphics &g, const Pack &p, Color bg, Color fg, RectF r, float q, float px) {
  if (p.logo) { box(g, rgb(0xffffff), r, q); GraphicsPath o; shape(o, r, q, q, q, q); Pen e(rgb(0x082046, .12f), 1); g.DrawPath(&e, &o); float s = r.Width * .78f; g.DrawImage(p.logo, RectF(r.X + (r.Width - s) / 2, r.Y + (r.Height - s) / 2, s, s)); }
  else { box(g, bg, r, q); words(g, p.name.substr(0, 1), 2, px, fg, r, 1, false, true); }
}

struct Btn { RectF r; int id; }; static std::vector<Btn> buttons; static RectF redRow;

/// The part that never changes: shadow, card and the round tab with the logo.
static void backdrop(float top, float height) {
  static float t0 = -1, h0; if (back && t0 == top && h0 == height) return; delete back; t0 = top; h0 = height;
  back = new Bitmap((int)(W * zoom), (int)(H * zoom), PixelFormat32bppPARGB); Graphics g(back); g.ScaleTransform(zoom, zoom); g.SetSmoothingMode(SmoothingModeAntiAlias); g.SetInterpolationMode(InterpolationModeHighQualityBicubic); g.SetPixelOffsetMode(PixelOffsetModeHalf);
  RectF c(L0, top + 46, 380, height - 46);
  for (int i = 0; i < 26; i++) { float s = 26.f - i; box(g, rgb(0x03123c, .0105f), RectF(c.X - s, c.Y - s + 14, c.Width + 2 * s, c.Height + 2 * s), 24 + s); }
  float w = 380 * .55f; if (logo) w = 32.f * logo->GetWidth() / logo->GetHeight() + 32;
  SolidBrush white(rgb(0xffffff)); GraphicsPath p; shape(p, c, 0, 24, 24, 24); g.FillPath(&white, &p); shape(p, RectF(L0, top, w, 48), 22, 24, 0, 0); g.FillPath(&white, &p);
  // The hollow corner between tab and card
  GraphicsPath k; float x = L0 + w, y = top + 46; k.AddLine(x - 1, y - 24, x, y - 24); k.AddArc(x, y - 48, 48.f, 48.f, 180.f, -90.f); k.AddLine(x + 24, y + 1, x - 1, y + 1); k.CloseFigure(); g.FillPath(&white, &k);
  if (logo) g.DrawImage(logo, RectF(L0 + 16, top + 8, w - 32, 32));
}

static double part(int i, double t) { const Pack &p = packs[i]; return p.state > 1 ? 1 : p.state == 1 ? .92 * (1 - exp(-(t - p.since) / 40)) : 0; }

static void paint(Graphics &g, double t) {
  int n = (int)packs.size(), failed = 0, ready = 0, firstBad = -1; for (int i = 0; i < n; i++) { if (packs[i].state == 3) { failed++; if (firstBad < 0) firstBad = i; } if (packs[i].state == 2) ready++; }
  bool over = phase == 4, need = phase == 1, copying = phase == 2; int cur = phase == 3 ? (int)now : -1; bool retry = cur >= 0 && again > 0; double tt = still ? 0 : t;
  S title = over ? text(failed ? L"almost" : L"s3w") : copying ? text(L"packing") : cur >= 0 ? packs[cur].name : text(L"hello");
  S line = over ? text(failed ? L"failB" : L"doneNow") : need ? text(L"stick") : copying ? text(L"copying") : cur >= 0 ? text(retry ? L"retryB" : L"busy") : text(L"helloB");
  bool note = takeOut && !over && cur >= 0; float height = 467 + (note ? 46 : 0) + (over && failed ? 18 : 0), top = H - 40 - height;
  backdrop(top, height); g.ResetTransform(); g.DrawImage(back, 0, 0, back->GetWidth(), back->GetHeight()); g.ScaleTransform(zoom, zoom);
  buttons.clear(); redRow = RectF();
  // Minimize
  RectF m(L0 + 348, top + 8, 28, 28); box(g, rgb(0xffffff), m, 14); box(g, rgb(0x3d4a60), RectF(m.X + 9, m.Y + 13, 10, 2), 1); buttons.push_back({ m, 1 });
  // Flashy throws each program onto the new PC (the same throw as src/throwing.ts)
  int mood = over ? (failed ? THINK : CHEER) : need ? THINK : retry && t - packs[cur].since < 5 ? SAD : phase == 0 ? WAVE : HAPPY;
  const float TURN = 1.3f, GO = 14 / 24.f, FLY = .5f; static double began = -1; bool busy = (cur >= 0 || copying) && !still && mood == HAPPY && throws; if (!busy) began = -1; else if (began < 0) began = t;
  double turns = busy ? (t - began) / TURN : 0; float hit = (float)(turns - GO - FLY), nudge = hit > 0 ? 2.5f * (float)exp(-fmod(hit, 1.) * TURN * 9) : 0;
  int shown = max(0, min((cur < 0 ? (over ? n : 0) : cur) - 7, n - 8)); // the PC shows eight programs at most
  // Scene
  float x = L0 + 14, y = top + 60; RectF s(x, y, 352, 142); GraphicsPath sp; shape(sp, s, 18, 18, 18, 18);
  { LinearGradientBrush b(PointF(x, y), PointF(x + 352, y + 142), rgb(0x0b63e5), rgb(0x0a46b4)); g.FillPath(&b, &sp); }
  g.SetClip(&sp);
  { GraphicsPath e; e.AddEllipse(x + 352 * .85f - 230, y + 142 - 170.f, 460.f, 340.f); PathGradientBrush b(&e); b.SetCenterColor(rgb(0x1fb6f0)); Color o = rgb(0x1fb6f0, 0); int k = 1; b.SetSurroundColors(&o, &k); g.FillPath(&b, &e); }
  float sway = (float)sin(tt * .7) * 5; box(g, rgb(0xffffff, .08f), RectF(x + 148, y - 10 + sway, 34, 34), 10); box(g, rgb(0xffffff, .05f), RectF(x + 186, y + 28 - sway, 34, 34), 10); box(g, rgb(0xffffff, .08f), RectF(x + 326, y + 12 + sway, 34, 34), 10); box(g, rgb(0xffffff, .08f), RectF(x - 10, y + 90 - sway, 34, 34), 10);
  // The new PC
  { float px = x + 352 - 20 - 124, py = y + 142 - 18 - 83 + nudge; RectF sc(px, py, 124, 76); box(g, rgb(0x0b1020), sc, 8); RectF in(px + 3, py + 3, 118, 70);
    if (over && !failed) { box(g, rgb(0x12a37a), in, 5); tick(g, rgb(0xffffff), px + 62, py + 38, 30, 4.5f); }
    else { box(g, rgb(0xeaf2ff), in, 5); for (int i = shown; i < n && i < shown + 8; i++) { int k = i - shown; RectF r(px + 10 + (k % 4) * 27.f, py + 9 + (k / 4) * 30.f, 23, 25); const Pack &p = packs[i];
      if (p.state == 2 && p.logo) letter(g, p, rgb(0x0b63e5), rgb(0xffffff), r, 6, 11); else { box(g, p.state == 2 ? rgb(0x0b63e5) : p.state == 3 ? rgb(0xd93a4b) : rgb(0x0b63e5, .12f), r, 6); if (p.state > 1) words(g, p.name.substr(0, 1), 2, 11, rgb(0xffffff), r, 1, false, true); } } }
    LinearGradientBrush f(PointF(0, py + 75), PointF(0, py + 84), rgb(0xdfe6f1), rgb(0xaeb9cb)); GraphicsPath o; shape(o, RectF(px - 11, py + 76, 146, 7), 2, 2, 6, 6); g.FillPath(&f, &o); }
  // What he throws: in his hand behind him, in the air in front
  auto app = [&](bool air) { for (int c = (int)turns; busy && c >= 0 && c > (int)turns - 2; c--) {
    float u = (float)(turns - c), w = (u - GO) / FLY; if (u < .04f || w >= 1 || (w > 0) != air) continue;
    float f = min(u, GO) * 24; int i = min(23, (int)f), j = (i + 1) % 24; f -= i; float fx = x + 4 + 140 * (HAND[i][0] + (HAND[j][0] - HAND[i][0]) * f), fy = y + 8 + 140 * (HAND[i][1] + (HAND[j][1] - HAND[i][1]) * f), z = 30 * min(1.f, (u - .04f) / .1f), r = -14 + 28 * min(1.f, u / GO);
    if (air) { int k = cur < 0 ? 0 : cur - shown; float X = x + 208 + (copying ? 62 : 21.5f + (k % 4) * 27), Y = y + 41 + (copying ? 38 : 21.5f + (k / 4) * 30); fx += (X - fx) * w; fy += (Y - fy) * w - 31 * (float)sin(w * 3.14159); z = 30 * (1 - .3f * w); r += w * 346; }
    if (z < 3) continue;
    GraphicsState o = g.Save(); g.TranslateTransform(fx, fy); g.RotateTransform(r); RectF q(-z / 2, -z / 2, z, z);
    if (copying) { box(g, rgb(0xffffff), q, z * .3f); box(g, rgb(0x0b63e5), RectF(-z * .26f, -z * .24f, z * .26f, z * .2f), z * .06f); box(g, rgb(0x0b63e5), RectF(-z * .26f, -z * .16f, z * .52f, z * .4f), z * .08f); }
    else letter(g, packs[cur], rgb(0xffffff), rgb(0x0b63e5), q, z * .3f, max(6.f, z * .47f));
    g.Restore(o);
  } };
  app(false);
  // Flashy
  if (busy) { int f = (int)(fmod(turns, 1.) * 24); float s = throws->GetWidth() / 6.f; g.DrawImage(throws, RectF(x + 4, y + 8, 140, 140), f % 6 * s, f / 6 * s, s, s, UnitPixel); }
  else { Bitmap *b = flashy[mood]; float up = (float)(sin(tt * 3.49) * .5 + .5) * -5; GraphicsState o = g.Save(); g.TranslateTransform(x + 74, y + 78 + up); g.RotateTransform((float)sin(tt * 3.49) * 1.2f); if (b) g.DrawImage(b, RectF(-70, -70, 140, 140)); g.Restore(o); }
  app(true);
  g.ResetClip();
  // Text
  y += 154; words(g, title, 2, 19, rgb(0x021b45), RectF(x + 6, y, 340, 26)); words(g, line, 0, 13, rgb(0x5a677d), RectF(x + 6, y + 27, 340, over && failed ? 58.f : 39.f), 0, true); y += 77 + (over && failed ? 18 : 0);
  // At most three programs: the one that is busy and the ones around it, at the end what failed
  int from = max(0, min((over ? (failed ? firstBad : n) : cur < 0 ? 0 : cur) - 1, n - 3));
  for (int i = from; i < n && i < from + 3; i++, y += 40) {
    const Pack &p = packs[i]; bool on = i == cur; RectF r(x, y, 352, 36), ic(x + 6, y + 5, 26, 26); if (on) box(g, rgb(0xe8f0fe), r, 12); if (p.state == 3) redRow = r;
    if (p.state == 2) { box(g, rgb(0xe2f6ef), ic, 8); tick(g, rgb(0x0c8a66), ic.X + 13, ic.Y + 13, 10, 2); } else if (p.state == 3) { box(g, rgb(0xfbe4e7), ic, 8); words(g, L"!", 2, 14, rgb(0xc42a3b), ic, 1, false, true); }
    else letter(g, p, on ? rgb(0x0b63e5) : rgb(0xeef1f6), on ? rgb(0xffffff) : rgb(0x6b778c), ic, 8, 12);
    S st = p.state == 3 ? text(L"fail") : p.state == 2 ? (p.restart ? text(L"okR") : L"") : on ? text(retry ? L"retry" : L"run") : L""; swap(st, L"{n}", num(again)); float w = st.empty() ? 0 : wide(g, st, 0, 12) + 4;
    words(g, p.name, on ? 1 : 0, 13, on ? rgb(0x021b45) : p.state == 2 ? rgb(0x1a2233) : rgb(0x5a677d), RectF(x + 42, y, 352 - 42 - 12 - w - 8, 36), 0, false, true); if (w) words(g, st, 0, 12, p.state == 3 ? rgb(0xc42a3b) : rgb(0x5a677d), RectF(x + 340 - w, y, w, 36), 2, false, true);
  }
  y = top + 46 + 14 + 142 + 12 + 65 + 12 + 116 + 12 + (over && failed ? 18 : 0);
  if (over) {
    bool re = restart && doReboot; float r = x + 346; auto b = [&](const S &t, int id, bool main) { float w = wide(g, t, 1, 13) + 34; RectF q(r - w, y + 1, w, 34); bool h = overButton == id; box(g, main ? rgb(h ? 0x0a52c0 : 0x0b63e5) : rgb(h ? 0xdfe5ee : 0xeef1f6), q, 17); words(g, t, 1, 13, main ? rgb(0xffffff) : rgb(0x1a2233), q, 1, false, true); buttons.push_back({ q, id }); r -= w + 10; };
    b(text(re ? L"nowRe" : L"start"), re ? 3 : 2, true); if (re) b(text(L"later"), 2, false);
    if (re) words(g, text(L"restart"), 0, 12, rgb(0x5a677d), RectF(x + 6, y, r - x - 10, 36), 0, true, true);
  } else {
    double all = 0; for (int i = 0; i < n; i++) all += part(i, t); all = copying ? copied : n ? all / n : 0; S of = text(L"of"); swap(of, L"{a}", num(ready)); swap(of, L"{b}", num(n)); float w = wide(g, of, 0, 12) + 4; RectF bar(x + 6, y + 14, 340 - w - 10, 8);
    box(g, rgb(0xeef1f6), bar, 4); bar.Width = max(8.f, bar.Width * (float)min(1., all)); LinearGradientBrush f(PointF(bar.X - 1, 0), PointF(bar.X + bar.Width + 1, 0), rgb(0x0b63e5), rgb(0x1fb6f0)); box(g, f, bar, 4); words(g, of, 0, 12, rgb(0x5a677d), RectF(x + 346 - w, y, w, 36), 2, false, true);
    if (note) { RectF q(x, y + 46, 352, 34); box(g, rgb(0xe2f6ef), q, 12); tick(g, rgb(0x0a6e52), q.X + 20, q.Y + 17, 9, 2); words(g, text(L"out"), 0, 13, rgb(0x0a6e52), RectF(q.X + 36, q.Y, 308, 34), 0, false, true); }
  }
}

static void draw() {
  static HDC mem; static HBITMAP bm; static void *bits; static float z; int w = (int)(W * zoom), h = (int)(H * zoom);
  if (!mem || z != zoom) { if (mem) { DeleteDC(mem); DeleteObject(bm); } delete back; back = NULL; z = zoom; mem = CreateCompatibleDC(NULL); BITMAPINFO i = {}; i.bmiHeader.biSize = sizeof i.bmiHeader; i.bmiHeader.biWidth = w; i.bmiHeader.biHeight = -h; i.bmiHeader.biPlanes = 1; i.bmiHeader.biBitCount = 32; bm = CreateDIBSection(mem, &i, DIB_RGB_COLORS, &bits, NULL, 0); SelectObject(mem, bm); }
  memset(bits, 0, (size_t)w * h * 4);
  { Bitmap b(w, h, w * 4, PixelFormat32bppPARGB, (BYTE *)bits); Graphics g(&b); g.SetSmoothingMode(SmoothingModeAntiAlias); g.SetTextRenderingHint(TextRenderingHintAntiAlias); g.SetInterpolationMode(InterpolationModeBilinear); g.SetPixelOffsetMode(PixelOffsetModeHalf); paint(g, clock_()); }
  POINT o = {}; SIZE s = { w, h }; BLENDFUNCTION f = { AC_SRC_OVER, 0, 255, AC_SRC_ALPHA }; UpdateLayeredWindow(win, NULL, NULL, &s, mem, &o, 0, &f, ULW_ALPHA);
}

static void corner() { RECT r; SystemParametersInfoW(SPI_GETWORKAREA, 0, &r, 0); SetWindowPos(win, NULL, r.right - (int)((W - 8) * zoom), r.bottom - (int)((H - 14) * zoom), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }

/// Leaves no program behind: a small command removes it once it is closed.
static void leave() {
  if (there(home + L"finished")) {
    bool bad = false; for (auto &p : packs) bad |= p.state == 3; S d = home.substr(0, home.size() - 1);
    S c = L"cmd.exe /d /c ping -n 4 127.0.0.1 >nul & del /q \"" + d + L"\\flashr-deployer.exe\" \"" + d + L"\\deploy.ini\" \"" + d + L"\\state.ini\" \"" + d + L"\\finished\"" + (bad ? S(L"") : L" & rd /s /q \"" + d + L"\""); c += L" & rd /s /q \"" + d + L"\\packages\"";
    STARTUPINFOW s = { sizeof s }; PROCESS_INFORMATION p; std::vector<wchar_t> l(c.begin(), c.end()); l.push_back(0); SetCurrentDirectoryW(L"C:\\"); if (CreateProcessW(NULL, l.data(), NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, L"C:\\", &s, &p)) { CloseHandle(p.hThread); CloseHandle(p.hProcess); }
  }
  DestroyWindow(win);
}

static LRESULT CALLBACK proc(HWND h, UINT m, WPARAM a, LPARAM b) {
  auto at = [&](POINT p) { ScreenToClient(h, &p); PointF f(p.x / zoom, p.y / zoom); for (auto &x : buttons) if (x.r.Contains(f)) return x.id; return redRow.Contains(f) ? 9 : 0; };
  switch (m) {
    case WM_TIMER: if (!IsIconic(h)) draw(); return 0;
    case WM_NCHITTEST: { POINT p = { (short)LOWORD(b), (short)HIWORD(b) }; return at(p) ? HTCLIENT : HTCAPTION; }
    case WM_MOUSEMOVE: { POINT p; GetCursorPos(&p); overButton = at(p); SetCursor(LoadCursor(NULL, overButton ? IDC_HAND : IDC_ARROW)); return 0; }
    case WM_NCMOUSEMOVE: overButton = -1; break;
    case WM_LBUTTONUP: { POINT p; GetCursorPos(&p); int i = at(p);
      if (i == 1) ShowWindow(h, SW_MINIMIZE); else if (i == 2) leave(); else if (i == 9) ShellExecuteW(NULL, L"open", L"notepad.exe", quoted(home + L"log.txt").c_str(), NULL, SW_SHOW);
      else if (i == 3) { leave(); STARTUPINFOW s = { sizeof s }; PROCESS_INFORMATION q; wchar_t l[] = L"shutdown.exe /r /t 8"; CreateProcessW(NULL, l, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, NULL, &s, &q); }
      return 0; }
    case WM_CLOSE: if (phase == 4) leave(); else ShowWindow(h, SW_MINIMIZE); return 0;
    // Installers may not restart the PC halfway
    case WM_QUERYENDSESSION: return phase == 4 || (b & ENDSESSION_CRITICAL);
    case WM_DPICHANGED: zoom = LOWORD(a) / 96.f; corner(); draw(); return 0;
    case WM_DISPLAYCHANGE: case WM_SETTINGCHANGE: if (phase != 4) corner(); break;
    case WM_DESTROY: PostQuitMessage(0); return 0;
  }
  return DefWindowProcW(h, m, a, b);
}

static int show(HINSTANCE me) {
  S ini = home + L"deploy.ini"; doCopy = value(L"deploy", L"copy", ini) == L"1"; doReboot = value(L"deploy", L"reboot", ini) == L"1"; int n = _wtoi(value(L"deploy", L"count", ini).c_str());
  GdiplusStartupInput in; ULONG_PTR tok; GdiplusStartup(&tok, &in, NULL);
  S st = home + L"state.ini"; restart = value(L"done", L"restart", st) == L"1"; S from = there(home + L"packages") ? home : stick();
  for (int i = 1; i <= n && i <= 2000; i++) {
    S k = num(i); const wchar_t *s = k.c_str(); Pack p = {}; p.id = value(s, L"id", ini); p.name = value(s, L"name", ini); p.file = value(s, L"file", ini); p.kind = value(s, L"kind", ini); p.args = value(s, L"args", ini); p.found = value(s, L"found", ini); p.codes = value(s, L"codes", ini); p.user = value(s, L"user", ini) == L"1"; p.restart = value(s, L"restart", ini) == L"1";
    if (p.id.empty() || p.file.empty()) continue;
    p.state = _wtoi(value(L"done", p.id.c_str(), st).c_str());
    // Kept in memory: the stick may come out
    HANDLE f = CreateFileW((from + L"packages\\" + p.id + L"\\flashr-logo.png").c_str(), GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL); if (f != INVALID_HANDLE_VALUE) { DWORD z = GetFileSize(f, NULL), r = 0; std::vector<BYTE> b(z < 1 << 20 ? z : 0); if (!b.empty() && ReadFile(f, b.data(), z, &r, NULL) && r == z) { IStream *q = SHCreateMemStream(b.data(), z); p.logo = Bitmap::FromStream(q); if (p.logo && p.logo->GetLastStatus() != Ok) { delete p.logo; p.logo = NULL; } } CloseHandle(f); }
    packs.push_back(p);
  }
  if (packs.empty()) return 1;
  fonts = new PrivateFontCollection; for (int i = 20; i < 23; i++) { void *p; DWORD z; res(i, &p, &z); fonts->AddMemoryFont(p, z); }
  logo = picture(10); for (int i = 0; i < 5; i++) flashy[i] = picture(11 + i); throws = picture(16);
  BOOL anim = TRUE; SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &anim, 0); still = !anim;
  HDC d = GetDC(NULL); zoom = GetDeviceCaps(d, LOGPIXELSX) / 96.f; ReleaseDC(NULL, d); RECT r; SystemParametersInfoW(SPI_GETWORKAREA, 0, &r, 0); zoom = min(zoom, (r.bottom - r.top) / H);
  WNDCLASSW c = {}; c.lpfnWndProc = proc; c.hInstance = me; c.lpszClassName = L"FlashrDeployer"; c.hCursor = LoadCursor(NULL, IDC_ARROW); c.hIcon = LoadIcon(me, MAKEINTRESOURCE(1)); RegisterClassW(&c);
  win = CreateWindowExW(WS_EX_LAYERED | WS_EX_APPWINDOW, c.lpszClassName, L"Flashr-Deployer", WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU, 0, 0, (int)(W * zoom), (int)(H * zoom), NULL, NULL, me, NULL); if (!win) return 1;
  corner(); draw(); ShowWindow(win, SW_SHOWNA); SetWindowPos(win, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE); SetTimer(win, 1, still ? 400 : 33, NULL);
  ShutdownBlockReasonCreate(win, text(L"busy").c_str()); CloseHandle(CreateThread(NULL, 0, work, NULL, 0, NULL));
  MSG m; while (GetMessageW(&m, NULL, 0, 0) > 0) { TranslateMessage(&m); DispatchMessageW(&m); if (phase == 4) ShutdownBlockReasonDestroy(win); }
  return 0;
}

int WINAPI wWinMain(HINSTANCE me, HINSTANCE, PWSTR line, int) {
  SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
  home = expand(L"%ProgramData%\\Flashr Deployer\\"); S how = line; SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
  if (how == L"prepare") { place(); return 0; }
  if (how == L"late") {
    if (there(home + L"finished")) return 0;
    if (!there(home + L"flashr-deployer.exe")) place();
    S l = quoted(home + L"flashr-deployer.exe") + L" run"; STARTUPINFOW s = { sizeof s }; PROCESS_INFORMATION p; std::vector<wchar_t> b(l.begin(), l.end()); b.push_back(0); if (CreateProcessW(NULL, b.data(), NULL, NULL, FALSE, 0, NULL, home.c_str(), &s, &p)) { CloseHandle(p.hThread); CloseHandle(p.hProcess); }
    return 0;
  }
  if (how != L"run" || setup_user() || there(home + L"finished")) return 0;
  CreateMutexW(NULL, FALSE, L"Global\\FlashrDeployer"); if (GetLastError()) return 0;
  // First the desktop, then the window
  for (int i = 0; i < 600 && !FindWindowW(L"Shell_TrayWnd", NULL); i++) Sleep(1000);
  Sleep(2000); CoInitializeEx(NULL, COINIT_APARTMENTTHREADED); return show(me);
}
