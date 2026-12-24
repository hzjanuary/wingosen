"""The corner notice after a switch between Vietnamese and English (ngosen-tray).

  python3 tools/vmtest/host/notice.py OUT_DIR

A watcher in the guest writes each time the notice comes, changes or goes; the
switches are made in two Notepad windows started here.
"""
import os
import sys
import time

import vm

OUT = sys.argv[1]
FILE = r'C:\t\notice.txt'
FAILED = []
WATCH = r'''
Add-Type @"
using System;using System.IO;using System.Text;using System.Threading;using System.Diagnostics;using System.Runtime.InteropServices;
public struct NR{public int L,T,R,B;} public struct NP{public int X,Y;}
public class NW{
[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr FindWindow(string c,string t);
[DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr h,out NR r);
[DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")]static extern IntPtr WindowFromPoint(NP p);
[DllImport("user32.dll")]static extern bool SetProcessDPIAware();
[DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
public static void Run(string file){ SetProcessDPIAware(); string last=""; Stopwatch t=Stopwatch.StartNew();
 while(!File.Exists(file+".stop")){ IntPtr h=FindWindow("NgoSenSwitchNotice",null); string now="gone";
  if(h!=IntPtr.Zero&&IsWindowVisible(h)){ NR r;GetWindowRect(h,out r); StringBuilder s=new StringBuilder(50);GetWindowText(h,s,50);
   NP p;p.X=(r.L+r.R)/2;p.Y=(r.T+r.B)/2; now=s+"|"+r.L+","+r.T+","+r.R+","+r.B+"|front "+(GetForegroundWindow()==h)+"|hit "+(WindowFromPoint(p)==h); }
  if(now!=last){ File.AppendAllText(file,t.ElapsedMilliseconds+"|"+now+"\n"); last=now; } Thread.Sleep(10); } } }
"@
[NW]::Run('C:\t\notice.txt')
'''


def check(what, got, want):
    ok = got == want
    print('ok  ' if ok else 'FAIL', what, repr(got), '' if ok else f'want {want!r}', flush=True)
    if not ok:
        FAILED.append(what)


def lines():
    return [line.split('|') for line in vm.gget(FILE).decode().splitlines()]


def seen(do, wait=2.8):
    """What came on screen from `do` on."""
    before = len(lines())
    do()
    time.sleep(wait)
    return lines()[before:]


def names(rows):
    return [r[1] for r in rows]


TOOLS = vm._WIN32 + r'''if(-not('NT' -as [type])){Add-Type 'using System;using System.Runtime.InteropServices;
public class NT{[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string c,string t);
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
[DllImport("user32.dll")]public static extern int SetWindowLong(IntPtr h,int i,int v);
[DllImport("user32.dll")]public static extern int GetWindowLong(IntPtr h,int i);
[DllImport("user32.dll")]public static extern bool SetWindowPos(IntPtr h,IntPtr a,int x,int y,int w,int c,uint f);
[DllImport("user32.dll")]public static extern int GetSystemMetrics(int i);
[DllImport("user32.dll",EntryPoint="SystemParametersInfoW")]public static extern bool Get(uint a,uint b,ref int v,uint f);
[DllImport("user32.dll",EntryPoint="SystemParametersInfoW")]public static extern bool Set(uint a,uint b,IntPtr v,uint f);}'}
'''


def switch(on):
    """The settings window's own message to the tray program (MSG_SET_TYPING): sure
    of the language, where Ctrl+Shift goes round all the keyboards in the list."""
    vm.u(TOOLS + f"[void][NT]::PostMessage([NT]::FindWindow('NgoSenTray',[NullString]::Value),0x8105,[IntPtr]{int(on)},[IntPtr]0)")


def per_window(value=None):
    """Windows' "a different input method for each app window"; returns what it was."""
    change = '' if value is None else f'; [void][NT]::Set(0x104F,0,[IntPtr]{value},2)'
    return int(vm.u(TOOLS + f'$v=0; [void][NT]::Get(0x104E,0,[ref]$v,0); $v{change}'))


def full_screen(pid, on):
    """Notepad without its frame over the whole screen, and back."""
    how = ('[void][NT]::SetWindowLong($h,-16,0x90000000); [void][NT]::SetWindowPos($h,[IntPtr]0,0,0,[NT]::GetSystemMetrics(0),[NT]::GetSystemMetrics(1),0x20)'
           if on else '[void][NT]::SetWindowLong($h,-16,0x14CF0000); [void][NT]::SetWindowPos($h,[IntPtr]0,60,60,600,400,0x20)')
    vm.u(TOOLS + f'$h=(Get-Process -Id {pid}).MainWindowHandle; {how}')


def setting(value):
    vm.u(r"$k='HKCU:\Software\NgoSen'; " + (f"Set-ItemProperty $k SwitchNotice '{value}'" if value else 'Remove-ItemProperty $k SwitchNotice -ea 0'))


def front(pid):
    """Brings the program's window forward; a run on another window proves nothing."""
    for _ in range(5):
        now = vm.u(vm._WIN32 + f"$h=(Get-Process -Id {pid}).MainWindowHandle; $p=0; "
                   "[void][VmW]::GetWindowThreadProcessId([VmW]::GetForegroundWindow(),[ref]$p); "
                   f"if($p -ne {pid}){{ [void][VmW]::ShowWindow($h,6); Start-Sleep -m 300; [void][VmW]::ShowWindow($h,9); Start-Sleep -m 400 }}; "
                   "[void][VmW]::GetWindowThreadProcessId([VmW]::GetForegroundWindow(),[ref]$p); $p").strip()
        if now == str(pid):
            return
    raise SystemExit(f'window of {pid} does not come to the front, {now} is there')


def main():
    os.makedirs(OUT, exist_ok=True)
    vi, en = 'Tiếng Việt', 'Tiếng Anh'
    kept = vm.u(r"(Get-ItemProperty 'HKCU:\Software\NgoSen').SwitchNotice").strip()
    was_per_window = per_window()
    vm.u(f"Remove-Item {FILE},{FILE}.stop -ea 0")
    vm.gput(r'C:\t\watch.ps1', b'\xef\xbb\xbf' + WATCH.encode())
    setting('')
    vm.u(r"Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File','C:\t\watch.ps1'")
    pids = [vm.u('(Start-Process notepad -PassThru).Id').strip() for _ in range(2)]
    one, two = pids
    try:
        time.sleep(3)
        front(one)
        switch(False)
        time.sleep(3)
        rows = seen(lambda: switch(True))
        check('a switch shows once and goes', names(rows), [vi, 'gone'])
        check('for two seconds', 1900 <= int(rows[1][0]) - int(rows[0][0]) <= 2300, True)
        check('takes no focus, lets clicks through', rows[0][3:], ['front False', 'hit False'])
        check('the same language again: none', names(seen(lambda: switch(True), 1.5)), [])
        check('and back', names(seen(lambda: switch(False))), [en, 'gone'])
        check('a second switch changes it in place', names(seen(lambda: (switch(True), time.sleep(0.5), switch(False)))), [vi, en, 'gone'])
        rows = seen(lambda: [(vm.held('CTRL', 'SHIFT'), time.sleep(0.5)) for _ in range(3)])
        check('Ctrl+Shift too', vi in names(rows), True)
        switch(True)
        time.sleep(2.5)
        for name, on in (('anh', False), ('viet', True)):
            switch(on)
            time.sleep(0.4)
            vm.shot(f'{OUT}/{name}.png')
            time.sleep(2)
        check('another app, the same language: none', names(seen(lambda: front(two))), [])
        per_window(1)
        front(two)
        switch(False)
        time.sleep(2.5)
        check('an app in the other language', names(seen(lambda: front(one))), [vi, 'gone'])
        check('and back to the first', names(seen(lambda: front(two))), [en, 'gone'])
        per_window(was_per_window)
        front(one)
        switch(True)
        time.sleep(2.5)
        for corner in ('bottom-left', 'top-right', 'top-left', 'bottom-right'):
            rows = seen(lambda: setting(corner), 1)
            print('    ', corner, rows[0][2] if rows else None)
            check(f'{corner} shows at once', names(rows), [vi])
        time.sleep(1.5)
        setting('off')
        check('off: none', names(seen(lambda: (switch(False), time.sleep(1), switch(True)), 1)), [])
        setting('')
        full_screen(one, True)
        time.sleep(2.5)
        check('full screen: none', names(seen(lambda: switch(False), 1.5)), [])
        full_screen(one, False)
        check('nor on leaving it', names(seen(lambda: front(one), 1.5)), [])
        check('the same window in its frame shows it', names(seen(lambda: switch(True))), [vi, 'gone'])
    finally:
        vm.u(f"foreach($i in {','.join(pids)}){{ Stop-Process -Id $i -ea 0 }}; New-Item {FILE}.stop -Force | Out-Null")
        setting(kept)
        per_window(was_per_window)
        with open(f'{OUT}/watch.txt', 'wb') as f:
            f.write(vm.gget(FILE))
    print(f'{len(FAILED)} failed', FAILED)
    return bool(FAILED)


if __name__ == '__main__':
    raise SystemExit(main())
