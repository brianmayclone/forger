"""The page and the game talk in numbers. They stand once in Rust and once in
web/events.js, and no compiler sees both. tools/web.py asks here before it
builds, so a number that was changed on one side only stops the build.
"""
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parent.parent


def flags(rust):
    """`const BAG: u32 = 1 << 1;` as {"BAG": 2}"""
    found = re.findall(r"^(?:pub )?const ([A-Z_]+): u32 = 1(?: << (\d+))?;", rust, re.M)
    return {name: 1 << int(by or 0) for name, by in found}


def keys(rust):
    """`"Enter" => (0x100, 0),` as {"Enter": 256}"""
    found = re.findall(r'^\s*"(\w+)" => \((0x[0-9a-fA-F]+),', rust, re.M)
    return {" " if name == "Space" else name: int(number, 16) for name, number in found}


def page(script, name):
    """The object `name` in a script, which has only plain numbers."""
    body = re.search(rf"export const {name} = \{{(.*?)\}};", script, re.S).group(1)
    return {a or b: int(number, 0) for a, b, number in re.findall(r'(?:"([^"]*)"|(\w+)): (\w+)', body)}


def differences(touch, named, script):
    out = []
    for what, game, here in (("SITUATION", flags(touch), page(script, "SITUATION")), ("NAMED", keys(named), page(script, "NAMED"))):
        if not game:
            out.append(f"{what}: nothing found in the game, has its source moved?")
        out += [f"{what}.{n}: {game.get(n)} in the game, {here.get(n)} in web/events.js" for n in sorted(game.keys() | here.keys()) if game.get(n) != here.get(n)]
    levels = re.search(r"DETAILS: \[Detail; (\d+)\]", touch)
    own = re.search(r"export const LEVELS = (\d+);", script)
    if not levels or levels.group(1) != own.group(1):
        out.append(f"LEVELS: {levels and levels.group(1)} in the game, {own.group(1)} in web/events.js")
    return out


def check():
    game = ROOT / "anyos" / "apps" / "forger" / "src"
    # Older versions of the game have all of it in one file.
    touch = "\n".join(f.read_text() for f in [game / "touch.rs", *sorted((game / "touch").glob("*.rs"))])
    wrong = differences(touch, (ROOT / "crates/platform/src/input.rs").read_text(), (ROOT / "web/events.js").read_text())
    if wrong:
        raise SystemExit("The game and the page mean different numbers:\n" + "\n".join(wrong))


if __name__ == "__main__":
    check()
    print("the numbers of the page and the game are the same")
