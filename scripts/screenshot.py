"""Render a program's terminal output to PNG: pty -> pyte -> HTML -> headless Chrome."""
import os, tempfile, pty, sys, time, select, fcntl, termios, struct, subprocess, html, json
import pyte
spec = json.loads(sys.argv[1])
cols, rows = spec.get("cols", 100), spec.get("rows", 30)
pid, fd = pty.fork()
if pid == 0:
    fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    os.chdir(spec["cwd"])
    os.execve(spec["argv"][0], spec["argv"], spec["env"])
screen = pyte.Screen(cols, rows); stream = pyte.ByteStream(screen)
def drain(t):
    end = time.time() + t
    while time.time() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            try: stream.feed(os.read(fd, 65536))
            except OSError: return
drain(spec.get("wait", 1.5))
for k in spec.get("keys", []):
    os.write(fd, k.encode().decode("unicode_escape").encode()); drain(0.4)
drain(0.5)
os.kill(pid, 9)
FG, BG = "#d8dee9", "#1d2129"
names = {"black":"#2e3440","red":"#cd0000","green":"#00cd00","brown":"#cdcd00","yellow":"#cdcd00","blue":"#0000ee",
 "magenta":"#cd00cd","cyan":"#00cdcd","white":"#e5e5e5","brightblack":"#7f7f7f","brightred":"#ff0000","brightgreen":"#00ff00",
 "brightbrown":"#ffff00","brightyellow":"#ffff00","brightblue":"#5c5cff","brightmagenta":"#ff00ff","brightcyan":"#00ffff","brightwhite":"#ffffff"}
def col(c, d):
    if c == "default": return d
    if c in names: return names[c]
    if len(c) == 6: return "#" + c
    return d
lines = []
last = spec.get("last_row", rows)
for y in range(min(rows, last)):
    row = screen.buffer[y]; out = []
    for x in range(cols):
        ch = row[x]; fg, bg = col(ch.fg, FG), col(ch.bg, BG)
        if ch.reverse: fg, bg = bg, fg
        st = f"color:{fg};background:{bg};" + ("font-weight:bold;" if ch.bold else "")
        out.append(f'<span style="{st}">{html.escape(ch.data or " ")}</span>')
    lines.append("".join(out))
title = html.escape(spec.get("title", ""))
doc = f"""<html><head><style>
body{{margin:0;background:#11141a;}}
.win{{display:inline-block;margin:24px;border-radius:10px;overflow:hidden;box-shadow:0 10px 30px rgba(0,0,0,.5);background:{BG}}}
.bar{{height:28px;background:#2a2f3a;display:flex;align-items:center;padding-left:12px;gap:8px;font:12px -apple-system,sans-serif;color:#9aa3b2}}
.d{{width:12px;height:12px;border-radius:6px;display:inline-block}}
pre{{margin:0;padding:12px 14px;font-family:'0xProto Nerd Font Mono';font-size:14px;line-height:19px;white-space:pre}}
</style></head><body><div class="win"><div class="bar"><span class="d" style="background:#ff5f57"></span><span class="d" style="background:#febc2e"></span><span class="d" style="background:#28c840"></span><span style="margin-left:10px">{title}</span></div><pre>{chr(10).join(lines)}</pre></div></body></html>"""
hp = spec["out"].replace(".png", ".html"); open(hp, "w").write(doc)
chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
import pwd
cenv = dict(os.environ, HOME=pwd.getpwuid(os.getuid()).pw_dir)  # never let Chrome see the fake HOME
subprocess.run([chrome, "--headless=new", "--use-mock-keychain", "--password-store=basic", "--no-first-run",
                "--user-data-dir=" + os.path.join(tempfile.gettempdir(), "chuckline-shot-chrome"), "--hide-scrollbars", "--force-device-scale-factor=2", f"--screenshot={spec['out']}",
                "--window-size=1400,1000", "file://" + hp], capture_output=True, env=cenv)
subprocess.run(["magick", spec["out"], "-fuzz", "2%", "-trim", "+repage", "-bordercolor", "#11141a", "-border", "40", spec["out"]])
print("wrote", spec["out"])
