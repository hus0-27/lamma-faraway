#!/usr/bin/env bash
# Sets up Lamma's own relay on a fresh Ubuntu server, the smallest one any company rents
# (512 MB of memory is enough). Run it on the server as root or a user with sudo:
#
#   curl -fsSL https://raw.githubusercontent.com/hus0-27/lamma-faraway/main/server/relay/setup.sh -o setup.sh
#   bash setup.sh relay.example.duckdns.org you@example.com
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
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y curl ca-certificates iptables-persistent

echo "== The relay (iroh-relay $VERSION, ready made by iroh)"
# Ready made, because building it needs more memory than the smallest servers have. A file
# that isn't exactly the one checked here is refused.
case "$(uname -m)" in
  x86_64) SUM="5bae9cb4a5cc08a727d2dc8cb1572908daf1311db60daff863b60cb021f53704" ;;
  aarch64) SUM="20ce9b66f2f288e6c7ae7debd3db798c9ae0d3a6d2ed3d16d7ef825377062171" ;;
  *) echo "No ready-made relay for a $(uname -m) machine."; exit 1 ;;
esac
WORK="$(mktemp -d)"
curl -fsSL "https://github.com/n0-computer/iroh/releases/download/v$VERSION/iroh-relay-v$VERSION-$(uname -m)-unknown-linux-musl.tar.gz" -o "$WORK/relay.tar.gz"
echo "$SUM  $WORK/relay.tar.gz" | sha256sum --check --quiet
tar -xzf "$WORK/relay.tar.gz" -C "$WORK"
sudo install -m 755 "$(find "$WORK" -type f -name iroh-relay | head -n 1)" /usr/local/bin/iroh-relay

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

[Install]
WantedBy=multi-user.target
UNIT

echo "== Open the ports on this machine (80, 443 TCP and 7842 UDP)"
# Oracle's Ubuntu images block everything but SSH in iptables; the cloud's own firewall
# (the "security list") must allow the same ports too: see README.md.
for rule in "-p tcp --dport 80" "-p tcp --dport 443" "-p udp --dport 7842"; do
  # shellcheck disable=SC2086
  sudo iptables -C INPUT $rule -j ACCEPT 2>/dev/null || sudo iptables -I INPUT 1 $rule -j ACCEPT
done
sudo netfilter-persistent save

sudo systemctl daemon-reload
sudo systemctl enable --now lamma-relay
sleep 5
sudo systemctl --no-pager status lamma-relay | head -n 5 || true

echo
echo "Done. Put this in Lamma (Settings > Sharing > Relay server):"
echo
echo "    https://$HOST/?token=$TOKEN"
echo
echo "The first visit may take half a minute while the certificate is fetched."
echo "Check it from any computer:  curl https://$HOST/ping"
