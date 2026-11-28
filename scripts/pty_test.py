import os, pty, sys, time, select, re
home, bash = sys.argv[1], sys.argv[2]
cmds = sys.argv[3:]
pid, fd = pty.fork()
if pid == 0:
    env = {"HOME": home, "PATH": home + "/.local/bin:/usr/local/cargo/bin:/usr/bin:/bin", "TERM": "xterm-256color",
           "COLORTERM": "truecolor", "LANG": "en_US.UTF-8", "USER": os.environ.get("USER","x")}
    env.update({k:v for k,v in os.environ.items() if k in ("CARGO_HOME","RUSTUP_HOME")}); os.execve(bash, [bash, "-l"], env)
out = b""
def drain(t=0.6):
    global out
    end = time.time() + t
    while time.time() < end:
        r,_,_ = select.select([fd],[],[],0.05)
        if r:
            try: out += os.read(fd, 65536)
            except OSError: return
drain(1.0)
for c in cmds:
    os.write(fd, (c + "\n").encode()); drain(0.8 if not c.startswith("sleep") else 3.0)
os.write(fd, b"exit\n"); drain(0.5)
txt = out.decode("utf-8", "replace")
txt = txt.replace("\x01","").replace("\x02","")
txt = re.sub(r"\x1b\[[0-9;]*m", "", txt)
txt = re.sub(r"\x1b\[\?[0-9]+[hl]", "", txt)
print(txt)
