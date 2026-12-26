# Lamma's own relay

When two computers can't connect to each other directly (many home, campus and phone
networks stop that), everything between them goes through a **relay**. Lamma uses iroh's
free public relays by default. They are shared with every iroh developer in the world and
slowed down on purpose, so a film fetched through them crawls (about 100 KB/s in our tests).

A relay of your own fixes that. It only passes encrypted data along: it can't see films,
chat or who watches what. It needs about 8 MB of memory, so the smallest server is enough.

## What you need

- A small Ubuntu server with a public IP address. Any company will do. What matters is the
  **data it may send each month**: a film fetched through the relay counts once for every
  friend who fetches it.
  - DigitalOcean's smallest one is $4 a month with 500 GB (checked in December 2026).
  - Oracle Cloud's free plan costs nothing, but often refuses new accounts at the last step.
- A free name for the server, for example from [DuckDNS](https://www.duckdns.org)
  (`lamma-relay.duckdns.org`).
- About 20 minutes.

## Steps

1. **Make the server.** Image **Ubuntu 24.04**, the smallest size, in a region between you
   and your friends. Sign in with an SSH key, and note the **public IP address**.
   - On DigitalOcean: *Create → Droplets*, Frankfurt, *Basic*, the $4 size.
   - On Oracle: *Compute → Instances → Create instance*, shape **Ampere
     (VM.Standard.A1.Flex)**, 1 OCPU. The free plan uses your home region, chosen at sign-up.

2. **Open the doors, if the company has a firewall of its own.** A new DigitalOcean server
   has none: nothing to do. On Oracle: *Networking → Virtual cloud networks → your network →
   Security lists → Default → Add ingress rules*, source `0.0.0.0/0`. The doors are:
   - TCP port **80** (for the certificate)
   - TCP port **443** (the relay)
   - UDP port **7842** (helps computers find a direct path to each other)

3. **Point a name at it.** On DuckDNS, make a subdomain and put the server's public IP in
   it. Wait a minute, then check that `ping lamma-relay.duckdns.org` shows that IP.

4. **Run the setup on the server.** Connect with SSH (`ssh root@IP` on DigitalOcean,
   `ssh -i the-key ubuntu@IP` on Oracle), then:

   ```sh
   curl -fsSL https://raw.githubusercontent.com/hus0-27/lamma-faraway/main/server/relay/setup.sh -o setup.sh
   bash setup.sh lamma-relay.duckdns.org you@example.com
   ```

   It installs the relay, gets an HTTPS certificate, makes a token so only Lamma
   can use your relay, and starts it (also after every restart). At the end it prints an
   address like:

   ```
   https://lamma-relay.duckdns.org/?token=Ab12…
   ```

5. **Tell Lamma.** Either:
   - each person puts that address in *Settings → Sharing → Relay server* and presses
     *Save* (it's used from the next time Lamma opens), or
   - build it into the app for everyone: on GitHub, *Settings → Secrets and variables →
     Actions → Variables → New repository variable*, name `LAMMA_RELAY_URL`, value the
     address. The next build carries it, and friends need to do nothing.

Lamma always keeps the public relays as a fallback, so if your server is ever down,
rooms still work, only slower.

## Looking after it

- See whether it's running: `sudo systemctl status lamma-relay`
- Its messages: `sudo journalctl -u lamma-relay -f`
- Restart it: `sudo systemctl restart lamma-relay`
- Update it later: run `setup.sh` again with the same name; the token stays the same.
- On Oracle's free plan: Oracle may take back free machines it thinks are unused. Check their current rules for
  "idle" Always Free instances; a relay that's used for film nights may be judged idle.
