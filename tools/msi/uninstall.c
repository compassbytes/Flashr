/* Sits next to Flashr when the MSI installed it, like the uninstall.exe of the normal installer:
   Flashr sees that it is installed (and not the portable version), and scripts can remove it with /S. */
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <msi.h>
#include <wchar.h>

int WINAPI wWinMain(HINSTANCE a, HINSTANCE b, PWSTR args, int show) {
    WCHAR code[39], sys[MAX_PATH], cmd[MAX_PATH + 80];
    (void)a; (void)b; (void)show;
    if (MsiEnumRelatedProductsW(L"{2EA4993E-484B-4FB8-A83D-D4836DAE889F}", 0, 0, code) != ERROR_SUCCESS) return 2;
    GetSystemDirectoryW(sys, MAX_PATH);
    swprintf(cmd, MAX_PATH + 80, L"\"%ls\\msiexec.exe\" /x %ls%ls", sys, code, wcsstr(args, L"/S") ? L" /qn /norestart" : L"");
    STARTUPINFOW s = { .cb = sizeof s }; PROCESS_INFORMATION p;
    /* Not waiting: this file is removed too */
    if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, 0, NULL, sys, &s, &p)) return 1;
    CloseHandle(p.hThread); CloseHandle(p.hProcess);
    return 0;
}
