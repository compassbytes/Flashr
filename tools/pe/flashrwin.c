/* Runs first in the Windows start files on a Flashr stick with Secure Boot. Reads which Windows was chosen in the menu,
   connects its ISO from the stick as a DVD drive and starts the setup on it. The ISO itself stays as it is.
   With a file flashr.pe next to it (name, place of the ISO) it runs in a WinPE of its own, such as OSDCloud: then it only connects the ISO.
   Build: x86_64-w64-mingw32-gcc -municode -Os -s -o flashrwin.exe flashrwin.c -ladvapi32 -luser32 */
#define _WIN32_WINNT 0x0602
#include <windows.h>
#include <initguid.h>
#include <virtdisk.h>
#include <conio.h>
#include <stdio.h>

typedef DWORD (WINAPI *Open)(PVIRTUAL_STORAGE_TYPE, PCWSTR, VIRTUAL_DISK_ACCESS_MASK, OPEN_VIRTUAL_DISK_FLAG, POPEN_VIRTUAL_DISK_PARAMETERS, PHANDLE);
typedef DWORD (WINAPI *Attach)(HANDLE, PSECURITY_DESCRIPTOR, ATTACH_VIRTUAL_DISK_FLAG, ULONG, PATTACH_VIRTUAL_DISK_PARAMETERS, LPOVERLAPPED);

typedef struct { char id[32]; WCHAR name[200], iso[600], answer[600]; } Choice;
static Choice list[64];
static int count;
static WCHAR start[64];   /* the hidden volume with the start files */

static int exists(const WCHAR *p) { return GetFileAttributesW(p) != INVALID_FILE_ATTRIBUTES; }

static int run(WCHAR *cmd, const WCHAR *dir) {
  STARTUPINFOW s = { .cb = sizeof s }; PROCESS_INFORMATION p; DWORD code = 1;
  if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, 0, NULL, dir, &s, &p)) { wprintf(L"  %ls: error %lu\n", cmd, GetLastError()); return -1; }
  WaitForSingleObject(p.hProcess, INFINITE); GetExitCodeProcess(p.hProcess, &code); CloseHandle(p.hThread); CloseHandle(p.hProcess); return (int)code;
}

/* Only Windows Setup itself has to be on the screen. This window shows when there is a question or an error. */
static void show(int on) {
  HWND w = GetConsoleWindow(); if (!w) return;
  ShowWindow(w, on ? SW_SHOW : SW_HIDE); if (on) SetForegroundWindow(w);
}

static int read_all(const WCHAR *path, char *buf, int max) {
  FILE *f = _wfopen(path, L"rb"); if (!f) return 0;
  int n = (int)fread(buf, 1, max - 1, f); fclose(f); buf[n] = 0; return n;
}

/* Calls f for every volume, also one without a drive letter. Stops when it returns 1. */
static int volumes(int (*f)(WCHAR *)) {
  WCHAR v[64]; HANDLE h = FindFirstVolumeW(v, 64); int hit = 0;
  if (h == INVALID_HANDLE_VALUE) return 0;
  do hit = f(v); while (!hit && FindNextVolumeW(h, v, 64));
  FindVolumeClose(h); return hit;
}

static void line(char **p, WCHAR *to, int max) {
  char *e = *p + strcspn(*p, "\r\n"), c = *e; *e = 0;
  if (!MultiByteToWideChar(CP_UTF8, 0, *p, -1, to, max)) to[0] = 0;
  if (c) { e++; if (c == '\r' && *e == '\n') e++; }
  *p = e;
}

/* The start files are on a hidden partition. That has no volume name either, so every partition is tried by number.
   The files v\<id>.win hold three lines: name, place of the ISO on the stick, answer file (may be empty). */
static int find_start(WCHAR *v) {
  WCHAR p[400]; static char buf[4096]; WIN32_FIND_DATAW d;
  swprintf(p, 400, L"%lsv\\*.win", v);
  HANDLE h = FindFirstFileW(p, &d);
  if (h == INVALID_HANDLE_VALUE) return 0;
  do {
    Choice *c = &list[count]; char *t = buf; int n = (int)wcslen(d.cFileName) - 4;
    if (n < 1 || n >= 32) continue;
    swprintf(p, 400, L"%lsv\\%ls", v, d.cFileName);
    if (!read_all(p, buf, sizeof buf)) continue;
    for (int i = 0; i < n; i++) c->id[i] = (char)d.cFileName[i];
    c->id[n] = 0;
    line(&t, c->name, 200); line(&t, c->iso, 600); line(&t, c->answer, 600);
    if (c->iso[0]) count++;
  } while (count < 64 && FindNextFileW(h, &d));
  FindClose(h); wcscpy(start, v); return count > 0;
}

static int find_disks(void) {
  WCHAR v[64];
  for (int d = 0; d < 32; d++) {
    swprintf(v, 64, L"\\\\?\\GLOBALROOT\\Device\\Harddisk%d\\Partition3\\", d);
    if (find_start(v)) return 1;
  }
  return 0;
}

static Choice *pick(void) {
  char env[2048], *p; WCHAR f[100];
  swprintf(f, 100, L"%lsv\\grubenv", start);
  if (read_all(f, env, sizeof env) && (p = strstr(env, "\npick="))) {
    p += 6; p[strcspn(p, "\r\n#")] = 0;
    for (int i = 0; i < count; i++) if (!strcmp(list[i].id, p)) return &list[i];
  }
  if (count == 1) return list;
  show(1);
  for (int i = 0; i < count; i++) wprintf(L"  %d  %ls\n", i + 1, list[i].name);
  for (;;) { int n = 0; wprintf(L"\nWhich one? Type the number and press Enter: "); if (wscanf(L"%d", &n) == 1 && n > 0 && n <= count) { show(0); return &list[n - 1]; } while (getwchar() != L'\n'); }
}

static Choice *want;
static WCHAR drive[MAX_PATH];
/* The volume with the ISO. Setup and the answer file need a drive letter, so it gets one when it has none. */
static int find_iso(WCHAR *v) {
  WCHAR p[700], names[600]; DWORD n = 0;
  swprintf(p, 700, L"%ls%ls", v, want->iso + 1);
  if (!exists(p)) return 0;
  if (GetVolumePathNamesForVolumeNameW(v, names, 600, &n) && names[0]) { wcscpy(drive, names); return 1; }
  for (WCHAR l = L'D'; l <= L'W'; l++) {
    swprintf(p, 700, L"%lc:\\", l);
    if (GetDriveTypeW(p) == DRIVE_NO_ROOT_DIR && SetVolumeMountPointW(p, v)) { wcscpy(drive, p); return 1; }
  }
  return 0;
}

static DWORD dvds(void) {
  DWORD m = 0; WCHAR r[] = L"A:\\";
  for (int i = 0; i < 26; i++) { r[0] = L'A' + i; if (GetDriveTypeW(r) == DRIVE_CDROM) m |= 1u << i; }
  return m;
}

static WCHAR dvd(DWORD before) {
  WCHAR p[40];
  for (int i = 0; i < 26; i++) {
    if (!(dvds() & ~before & 1u << i)) continue;
    swprintf(p, 40, L"%lc:\\setup.exe", L'A' + i);
    if (exists(p)) return L'A' + i;
  }
  return 0;
}

static DWORD link_iso(const WCHAR *iso) {
  HMODULE m = LoadLibraryW(L"virtdisk.dll"); HANDLE h; DWORD e = ERROR_MOD_NOT_FOUND;
  Open open = m ? (Open)(void *)GetProcAddress(m, "OpenVirtualDisk") : 0; Attach attach = m ? (Attach)(void *)GetProcAddress(m, "AttachVirtualDisk") : 0;
  if (!open || !attach) return e;
  for (int i = 0; i < 10; i++) {
    VIRTUAL_STORAGE_TYPE t = { VIRTUAL_STORAGE_TYPE_DEVICE_UNKNOWN };
    OPEN_VIRTUAL_DISK_PARAMETERS o = { .Version = OPEN_VIRTUAL_DISK_VERSION_1 };
    ATTACH_VIRTUAL_DISK_PARAMETERS a = { .Version = ATTACH_VIRTUAL_DISK_VERSION_1 };
    e = open(&t, iso, VIRTUAL_DISK_ACCESS_READ, OPEN_VIRTUAL_DISK_FLAG_NONE, &o, &h);
    if (!e) { e = attach(h, NULL, ATTACH_VIRTUAL_DISK_FLAG_READ_ONLY | ATTACH_VIRTUAL_DISK_FLAG_PERMANENT_LIFETIME, 0, &a, NULL); CloseHandle(h); if (!e) return 0; }
    Sleep(1000);
  }
  return e;
}

/* The same as with Secure Boot off: Windows 11 also installs on PCs that Microsoft does not list. */
static void bypass(void) {
  static const WCHAR *k[] = { L"BypassTPMCheck", L"BypassSecureBootCheck", L"BypassCPUCheck", L"BypassRAMCheck", L"BypassStorageCheck" };
  HKEY h; DWORD one = 1;
  if (RegCreateKeyExW(HKEY_LOCAL_MACHINE, L"SYSTEM\\Setup\\LabConfig", 0, NULL, 0, KEY_SET_VALUE, NULL, &h, NULL)) return;
  for (int i = 0; i < 5; i++) RegSetValueExW(h, k[i], 0, REG_DWORD, (BYTE *)&one, 4);
  RegCloseKey(h);
}

/* 1 = use the settings from Flashr, 0 = the user pressed N */
static int question(void) {
  for (int s = 10; s > 0; s--) {
    wprintf(L"\rYour Flashr settings are used. Press N to start without them, Enter to go on (%d) ", s); fflush(stdout);
    for (int i = 0; i < 10; i++) { if (_kbhit()) { int c = _getch(); if (c == 'n' || c == 'N') { puts(""); return 0; } if (c == 13) { puts(""); return 1; } } Sleep(100); }
  }
  puts(""); return 1;
}

static int ask(void) { show(1); int yes = question(); show(0); return yes; }

static int stop(const WCHAR *what) {
  WCHAR cmd[] = L"cmd.exe /k";
  show(1);
  wprintf(L"\n%ls\nTurn the PC off, or type exit to restart.\n", what); run(cmd, NULL); return 1;
}

/* Setup writes its own log (UTF-8 or UTF-16). The end of it says why it stopped. */
static void tail(const WCHAR *path, int lines) {
  FILE *f = _wfopen(path, L"rb"); static char b[60001]; static WCHAR w[60001]; long n; if (!f) return;
  fseek(f, 0, SEEK_END); n = ftell(f); fseek(f, n > 60000 ? (n - 60000) & ~1L : 0, SEEK_SET);
  n = (long)fread(b, 1, 60000, f); fclose(f); b[n] = 0;
  if (n > 3 && !b[1] && !b[3]) { memcpy(w, b, n); w[n / 2] = 0; } else if (!MultiByteToWideChar(CP_UTF8, 0, b, -1, w, 60001)) return;
  WCHAR *p = w + wcslen(w);
  while (p > w && lines) if (*--p == L'\n' && p[1]) lines--;
  wprintf(L"\n%ls:\n%ls\n", path, *p == L'\n' ? p + 1 : p);
}

/* A WinPE with its own program: that starts after this one, also when the ISO could not be connected. */
static int pe(char *text) {
  static Choice c; WCHAR path[900]; DWORD before, e;
  line(&text, c.name, 200); line(&text, c.iso, 600); want = &c;
  SetConsoleTitleW(L"Flashr");
  wprintf(L"\n  FLASHR\n\nConnecting %ls...\n", c.name);
  for (int i = 0; i < 40 && !volumes(find_iso); i++) Sleep(1000);
  if (!drive[0]) { wprintf(L"This file was not found on the stick: %ls\n", c.iso); Sleep(8000); return 1; }
  swprintf(path, 900, L"%ls%ls", drive, c.iso + 1);
  before = dvds();
  if ((e = link_iso(path))) { wprintf(L"The ISO could not be opened (error %lu): %ls\n", e, path); Sleep(8000); return 1; }
  for (int i = 0; i < 60 && !(dvds() & ~before); i++) Sleep(500);
  return 0;
}

int wmain(void) {
  WCHAR cmd[900], path[900], l = 0; DWORD e, before; int code;
  static char text[4096]; WCHAR self[MAX_PATH], *end;
  GetModuleFileNameW(NULL, self, MAX_PATH - 10); if ((end = wcsrchr(self, L'\\'))) wcscpy(end + 1, L"flashr.pe");
  if (end && read_all(self, text, sizeof text)) return pe(text);
  show(0);
  SetConsoleTitleW(L"Flashr");
  wprintf(L"\n  FLASHR\n\nStarting Windows Setup from the stick...\n");
  wcscpy(cmd, L"wpeinit.exe"); run(cmd, NULL);
  for (int i = 0; i < 40 && !find_disks(); i++) Sleep(1000);
  if (!count) return stop(L"The start files on the stick were not found.");
  want = pick();
  wprintf(L"%ls\n", want->name);
  for (int i = 0; i < 40 && !volumes(find_iso); i++) Sleep(1000);
  if (!drive[0]) { swprintf(path, 900, L"This file is not on the stick any more: %ls\nOpen the stick in Flashr once and try again.", want->iso); return stop(path); }
  swprintf(path, 900, L"%ls%ls", drive, want->iso + 1);
  before = dvds();
  if ((e = link_iso(path))) { swprintf(cmd, 900, L"The ISO could not be opened (error %lu): %ls", e, path); return stop(cmd); }
  for (int i = 0; i < 60 && !(l = dvd(before)); i++) Sleep(500);
  if (!l) return stop(L"The ISO is connected, but there is no Windows Setup on it.");
  bypass();
  /* The setup in memory finds its files on the DVD, the same way as from a real one */
  if (exists(L"X:\\setup.exe")) wcscpy(cmd, L"X:\\setup.exe"); else swprintf(cmd, 900, L"%lc:\\setup.exe", l);
  if (want->answer[0]) {
    swprintf(path, 900, L"%ls%ls", drive, want->answer + 1);
    if (exists(path) && ask() && CopyFileW(path, L"X:\\flashr.xml", FALSE)) wcscat(cmd, L" /unattend:X:\\flashr.xml");
  }
  code = run(cmd, L"X:\\");
  if (code < 0) {
    tail(L"X:\\Windows\\Panther\\setupact.log", 14); tail(L"X:\\Windows\\Panther\\setuperr.log", 14);
    swprintf(cmd, 900, L"Windows Setup stopped by itself (0x%08X).", code); return stop(cmd);
  }
  return 0;
}
