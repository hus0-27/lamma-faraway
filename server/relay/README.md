# Lamma's own relay

When two computers can't connect to each other directly (many home, campus and phone
networks stop that), everything between them goes through a **relay**. Lamma uses iroh's
free public relays by default. They are shared with every iroh developer in the world and
slowed down on purpose, so a film fetched through them crawls (about 100 KB/s in our tests).

A relay of your own fixes that. It only passes encrypted data along: it can't see films,
chat or who watches what. It costs nothing on Oracle Cloud's free plan.

## What you need

- An Oracle Cloud account (free plan; it asks for a card to check you're a person and puts
  a $1 hold that is released after a few days).
- A free name for the server, for example from [DuckDNS](https://www.duckdns.org)
  (`lamma-relay.duckdns.org`).
- About 30 minutes.

## Steps

1. **Make the server.** In Oracle Cloud: *Compute → Instances → Create instance*.
   - Image: **Ubuntu 24.04** (or 22.04).
   - Shape: **Ampere (VM.Standard.A1.Flex)**, 1 OCPU and 6 GB of memory is plenty.
   - Region: choose one between you and your friends (Dubai or Jeddah sits between
     Malaysia and Algeria). The free plan uses your home region, chosen at sign-up.
   - Keep the SSH key it offers to download.
   - Note the server's **public IP address**.

2. **Open the doors in Oracle's firewall.** *Networking → Virtual cloud networks → your
   network → Security lists → Default → Add ingress rules*, source `0.0.0.0/0`:
   - TCP port **80** (for the certificate)
   - TCP port **443** (the relay)
   - UDP port **7842** (helps computers find a direct path to each other)

3. **Point a name at it.** On DuckDNS, make a subdomain and put the server's public IP in
   it. Wait a minute, then check that `ping lamma-relay.duckdns.org` shows that IP.

4. **Run the setup on the server.** Connect with SSH (`ssh -i the-key ubuntu@IP`), then:

   Copy the script up from your own computer first, so that what runs on the server is
   the script you have in front of you (run this on your computer, in the project folder):

   ```sh
   scp -i the-key server/relay/setup.sh ubuntu@IP:
   ```

   Then, on the server:

   ```sh
   bash setup.sh lamma-relay.duckdns.org you@example.com
   ```

   It builds and installs the relay, gets an HTTPS certificate, makes a token so only Lamma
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
- Update it later: copy the newer `setup.sh` up and run it again with the same name. The
  token stays the same, and the relay starts again with the new version.
- The relay runs as a user of its own that cannot log in. It may listen on the web's ports
  and write its certificates in `/var/lib/lamma-relay`; the rest of the server it can only
  read, or not see at all.
- Oracle may take back free machines it thinks are unused. Check their current rules for
  "idle" Always Free instances; a relay that's used for film nights may be judged idle.
