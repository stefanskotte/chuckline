set -e
apt-get update -qq && apt-get install -y -qq python3 git locales >/dev/null 2>&1
useradd -m tester; mkdir -p /home/tester/.local/bin; cp /t/chuckline-musl /home/tester/.local/bin/chuckline; chown -R tester /home/tester
echo "--- $(grep PRETTY /etc/os-release) / $(bash --version | head -1)"
echo "--- stock ~/.profile already loads .bashrc:"; grep -c bashrc /home/tester/.profile
su tester -c '~/.local/bin/chuckline install 2>&1 | grep -vE "^$"'
echo "--- .profile untouched? lines with chuckline: $(grep -c chuckline /home/tester/.profile || true)"
su tester -c 'python3 /t/pty_test.py /home/tester /bin/bash "cd /etc" false "cd ~" "chuckline config set newline true >/dev/null" "chuckline theme set nord" true'
