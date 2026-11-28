set -e
command -v python3 >/dev/null || (apt-get update -qq && apt-get install -y -qq python3 >/dev/null)
useradd -m tester
cp -r /repo /home/tester/src && rm -rf /home/tester/src/target && chown -R tester /home/tester/src
echo "--- bash $(bash --version | head -1)"
su tester -c 'cd ~/src && export CARGO_HOME=/usr/local/cargo RUSTUP_HOME=/usr/local/rustup PATH=/usr/local/cargo/bin:$PATH && ./install.sh --from-source 2>&1 | tail -6'
echo "--- shell files"; cat /home/tester/.bashrc | tail -4; ls -a /home/tester | grep -E 'profile|bash'
su tester -c 'cd ~/src && git init -q && git -c user.email=t@t -c user.name=t commit -qm init --allow-empty && touch new.txt'
su tester -c 'python3 /t/pty_test.py /home/tester /bin/bash "cd ~/src" false "true | false" "sleep 2.2" "sleep 30 &" "mkdir -p ~/\"\\\$(touch PWNED)\" && cd ~/\"\\\$(touch PWNED)\" && cd ~/src" "ls ~ | grep -c ^PWNED" "chuckline doctor 2>&1 | grep -E \"✘|!|login shell|PROMPT_COMMAND|UTF|problem|All good\""'
su tester -c '~/.local/bin/chuckline bench --n 30 2>&1 | head -3' || true
# static musl build for stage 2
rustup target add $(uname -m)-unknown-linux-musl >/dev/null 2>&1
command -v musl-gcc >/dev/null || (apt-get install -y -qq musl-tools >/dev/null 2>&1 || true)
cd /home/tester/src && cargo build --release --quiet --target $(uname -m)-unknown-linux-musl && cp target/$(uname -m)-unknown-linux-musl/release/chuckline /t/chuckline-musl && file /t/chuckline-musl 2>/dev/null || ls -la /t/chuckline-musl
