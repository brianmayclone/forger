# Forger server

Keeps a world running for others, without window and sound. Players need the
same version of the game, so update the server when the game updates.

It plays on the local network until you decide otherwise. The settings are in
`server.conf`, which is written at the first start and explains itself.
Restart the server after a change.

## Try it

Start `forger-server` in a terminal. Ctrl+C saves the world and ends it. It
prints an invitation: players enter it in the game, with the address of your
computer instead of `ADDRESS`. Its last part is the key of your server, so
nobody else can pretend to be it.

## As a service

| System | Start | Settings and worlds |
|---|---|---|
| Debian, Ubuntu | install the `.deb`, then `sudo systemctl enable --now forger-server` | `/var/lib/forger-server/.forger` |
| Windows | run `install-service.cmd` as administrator | `C:\ProgramData\Forger Server\.forger` |
| macOS | `./install-service.sh`, runs while you are logged in | `~/.forger` |

The service has an account of its own with few rights on Linux and Windows.
On macOS it runs as you.

## Orders

`stop`, `save`, `who`, `say TEXT`, `kick NAME`, `ban NAME`, `pardon NAME` and
`forget NAME`, which frees a name whose player has lost the key.

    forger-server --tell=who                                    # started by yourself, macOS
    sudo -H -u forger-server forger-server --tell=who           # service on Linux
    "C:\Program Files\Forger Server\forger-server.exe" --service --tell=who   # Windows, as administrator

The answers are in `server.log` beside the settings, on Linux also in
`journalctl -u forger-server`.

## On the internet

1. Set a `password`. It is replaced by a hash at the next start.
2. Set `internet = yes`.
3. Forward the port (TCP 25733) in your router and allow it in the firewall.

Connections are encrypted. Wrong passwords make an address wait, longer each
time. Keep the server up to date and make copies of the folder `worlds`.
