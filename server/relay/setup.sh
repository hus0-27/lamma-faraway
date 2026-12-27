#!/usr/bin/env bash
# Sets up Lamma's own relay on a fresh Ubuntu server (for example Oracle Cloud's free
# Ampere machine). Copy it there from your own copy of the project, then run it on the
# server as a normal user with sudo:
#
#   scp server/relay/setup.sh ubuntu@IP:                      (on your computer)
#   bash setup.sh relay.example.duckdns.org you@example.com   (on the server)
#
# It installs the relay, gets a free HTTPS certificate from Let's Encrypt, makes a token so
# only Lamma can use the relay, and starts it now and after every restart. At the end it
# prints the address to put in Lamma (Settings > Sharing > Relay server).
set -euo pipefail

HOST="${1:-}"
EMAIL="${2:-}"
if [[ -z "$HOST" || -z "$EMAIL" ]]; then
  echo "Usage: bash setup.sh <relay host name> <your email for the certificate>"
  echo "Example: bash setup.sh lamma-relay.duckdns.org hussam@example.com"
  exit 1
fi
VERSION="1.7.0"

echo "== Packages"
sudo apt-get update -y
sudo apt-get install -y build-essential pkg-config curl ca-certificates iptables-persistent

echo "== Rust (to build the relay)"
if ! command -v cargo >/dev/null; then
  curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
fi
# shellcheck disable=SC1091
source "$HOME/.cargo/env"

echo "== The relay (iroh-relay $VERSION, takes a few minutes)"
cargo install iroh-relay --version "$VERSION" --features server --locked
sudo install -m 755 "$HOME/.cargo/bin/iroh-relay" /usr/local/bin/iroh-relay

echo "== A user and a folder for it"
sudo useradd --system --home /var/lib/lamma-relay --create-home --shell /usr/sbin/nologin lamma-relay 2>/dev/null || true
sudo mkdir -p /etc/lamma-relay

TOKEN_FILE=/etc/lamma-relay/token
if ! sudo test -s "$TOKEN_FILE"; then
  head -c 24 /dev/urandom | base64 | tr -dc 'A-Za-z0-9' | head -c 32 | sudo tee "$TOKEN_FILE" >/dev/null
fi
TOKEN="$(sudo cat "$TOKEN_FILE")"

sudo tee /etc/lamma-relay/relay.toml >/dev/null <<TOML
# Lamma's relay. Only apps that know the token may relay through it.
enable_relay = true
http_bind_addr = "[::]:80"
enable_quic_addr_discovery = true
enable_metrics = false

[tls]
cert_mode = "LetsEncrypt"
hostname = ["$HOST"]
contact = "$EMAIL"
prod_tls = true
cert_dir = "/var/lib/lamma-relay/certs"

[access]
shared_token = ["$TOKEN"]
TOML
sudo chown -R lamma-relay: /var/lib/lamma-relay
sudo chmod 640 /etc/lamma-relay/relay.toml "$TOKEN_FILE"
sudo chgrp lamma-relay /etc/lamma-relay/relay.toml "$TOKEN_FILE"

echo "== Start it with the machine"
sudo tee /etc/systemd/system/lamma-relay.service >/dev/null <<UNIT
[Unit]
Description=Lamma relay
After=network-online.target
Wants=network-online.target

[Service]
User=lamma-relay
ExecStart=/usr/local/bin/iroh-relay --config-path /etc/lamma-relay/relay.toml
Restart=always
RestartSec=3
AmbientCapabilities=CAP_NET_BIND_SERVICE
LimitNOFILE=65536
# The relay may listen on the web's ports and keep its certificates in its own folder.
# The rest of the machine it can only read, or not see at all.
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
NoNewPrivileges=true
ProtectSystem=strict
ReadWritePaths=/var/lib/lamma-relay
ProtectHome=true
PrivateTmp=true
PrivateDevices=true
ProtectKernelTunables=true
ProtectKernelModules=true
ProtectKernelLogs=true
ProtectControlGroups=true
ProtectClock=true
ProtectHostname=true
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
RestrictNamespaces=true
RestrictRealtime=true
RestrictSUIDSGID=true
LockPersonality=true
SystemCallArchitectures=native
UMask=0077

[Install]
WantedBy=multi-user.target
UNIT

echo "== Open the ports on this machine (80, 443 TCP and 7842 UDP)"
# Oracle's Ubuntu images block everything but SSH in iptables; the cloud's own firewall
# (the "security list") must allow the same ports too: see README.md.
# Each door goes just above the first rule that turns everyone else away. A machine with
# no such rule gets the doors at the end of its list.
for rule in "-p tcp --dport 80" "-p tcp --dport 443" "-p udp --dport 7842"; do
  # shellcheck disable=SC2086
  if ! sudo iptables -C INPUT $rule -j ACCEPT 2>/dev/null; then
    before="$(sudo iptables -L INPUT -n --line-numbers | awk '($2 == "REJECT" || $2 == "DROP") && !found { print $1; found = 1 }')"
    if [[ -n "$before" ]]; then
      # shellcheck disable=SC2086
      sudo iptables -I INPUT "$before" $rule -j ACCEPT
    else
      # shellcheck disable=SC2086
      sudo iptables -A INPUT $rule -j ACCEPT
    fi
  fi
done
sudo netfilter-persistent save

sudo systemctl daemon-reload
sudo systemctl enable lamma-relay
# Start it, or start it again: a relay that was already running takes the new version now.
sudo systemctl restart lamma-relay
sleep 8
sudo systemctl --no-pager status lamma-relay | head -n 5 || true
restarts="$(systemctl show -p NRestarts --value lamma-relay 2>/dev/null || echo 0)"
if ! systemctl is-active --quiet lamma-relay || [[ "${restarts:-0}" != "0" ]]; then
  echo
  echo "The relay did not stay up. Its last messages:"
  sudo journalctl -u lamma-relay -n 20 --no-pager || true
  echo
  echo "Nothing is lost: Lamma keeps using the public relays. Keep these lines for"
  echo "whoever helps you with the server."
  exit 1
fi

echo
echo "Done. Put this in Lamma (Settings > Sharing > Relay server):"
echo
echo "    https://$HOST/?token=$TOKEN"
echo
echo "The first visit may take half a minute while the certificate is fetched."
echo "Check it from any computer:  curl https://$HOST/ping"
