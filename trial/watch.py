"""Trial only: started outside the job's own processes (WMI). When the rounds stand still it writes what runs, then ends the suspects one at a time and
writes which one sets the rounds free. Everything goes to files: a pipe could stand still as well. watch.py FOLDER"""
import subprocess, sys, time
from pathlib import Path

d = Path(sys.argv[1]); beat, done, log = d / "beat", d / "done", d / "watch.log"
STALL = 200


def say(*a):
    with open(log, "a", encoding="utf-8") as f:
        print(time.strftime("%H:%M:%S"), *a, file=f)


def run(name, cmd, limit=60):
    out = d / f"out-{time.time():.0f}.txt"
    with open(out, "wb") as f:
        p = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=f, stderr=f)
        try:
            code = p.wait(limit)
        except subprocess.TimeoutExpired:
            p.kill(); code = "no answer"
    say(f"--- {name}: {code}\n" + out.read_text(encoding="utf-8", errors="replace")[:14000])


def ps(text, name, limit=90):
    run(name, ["powershell", "-NoProfile", "-Command", text], limit)


def last():
    return max((p.stat().st_mtime for p in (beat, d / "round.log") if p.exists()), default=time.time())


def free(since):
    end = time.time() + 20
    while time.time() < end:
        if done.exists() or (beat.exists() and beat.stat().st_mtime > since):
            return True
        time.sleep(1)
    return False


say("on guard")
while not done.exists():
    time.sleep(5)
    if time.time() - last() < STALL:
        continue
    since = time.time()
    say("STANDS STILL since", time.strftime("%H:%M:%S", time.localtime(last())), "| beat:", beat.read_text() if beat.exists() else None)
    if (d / "round.log").exists():
        say("round.log\n" + (d / "round.log").read_text(encoding="utf-8", errors="replace")[-5000:])
    say("phases\n" + "\n".join((d / "phases").read_text(encoding="utf-8").splitlines()[-6:]) if (d / "phases").exists() else "no phases")
    run("tasklist", ["tasklist", "/FO", "CSV"])
    ps("Get-CimInstance Win32_Process | Sort-Object CreationDate | Select-Object -Last 70 | ForEach-Object { '{0} (parent {1}) {2:HH:mm:ss} {3} {4}' -f $_.ProcessId, $_.ParentProcessId, $_.CreationDate, $_.Name, $_.CommandLine }", "processes")
    ps("Get-Process Runner.Worker,Runner.Listener,bash,python,mzlab,setup,tasklist,powershell,explorer,msedgewebview2,Un_* -ErrorAction SilentlyContinue | ForEach-Object { $p=$_; "
       "'{0} {1} cpu {2} answers {3} window [{4}]' -f $p.Id,$p.Name,$p.CPU,$p.Responding,$p.MainWindowTitle; $p.Threads | Group-Object ThreadState,WaitReason | ForEach-Object { '    ' + $_.Count + ' x ' + $_.Name } }", "threads")
    ps("$o=Get-CimInstance Win32_OperatingSystem; 'free memory kB ' + $o.FreePhysicalMemory + ' of ' + $o.TotalVisibleMemorySize; Get-PSDrive C,D | Out-String; "
       "Get-WinEvent -FilterHashtable @{LogName='System','Application'; Level=1,2,3; StartTime=(Get-Date).AddMinutes(-15)} -MaxEvents 25 -ErrorAction SilentlyContinue | ForEach-Object { '{0:HH:mm:ss} {1} {2} {3}' -f $_.TimeCreated,$_.ProviderName,$_.Id,($_.Message -replace '\\s+',' ').Substring(0,[Math]::Min(220,$_.Message.Length)) }", "machine")
    for image in ("Un_*", "uninstall.exe", "setup.exe", "msedgewebview2.exe", "mzlab.exe", "notepad.exe", "tasklist.exe", "powershell.exe", "cut.exe", "tail.exe"):
        run(f"end {image}", ["taskkill", "/F", "/T", "/IM", image], 30)
        if free(since):
            say("FREE after the end of", image); break
    else:
        # the check and the shell last: with them the step itself ends
        for image in ("python.exe", "bash.exe"):
            ps(f"Get-Process {image[:-4]} -ErrorAction SilentlyContinue | Where-Object Id -ne {__import__('os').getpid()} | ForEach-Object {{ $_.Id; Stop-Process -Id $_.Id -Force }}; Start-Sleep 3; 'left:'; Get-Process {image[:-4]} -ErrorAction SilentlyContinue | ForEach-Object {{ $_.Id }}", f"end {image}")
            if free(since):
                say("FREE after the end of", image); break
        else:
            say("nothing set it free"); break
say("over")
