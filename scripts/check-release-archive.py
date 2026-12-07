"""Checks a release archive the way a stranger would look inside it.

    python scripts/check-release-archive.py <archive> <its .sha256> [word ...]

- The archive's SHA-256 must be the one in the .sha256 file, and the file
  must name the archive.
- It must unpack into exactly one top folder, named as the archive is,
  with no backslashes and no absolute or parent paths in its entries.
- It must hold the program, README.md, LICENSE, NOTICE and TRADEMARKS.md
  (and on Windows Microsoft's two terminal files with their licence).
- No file in it may contain any of the words given, as plain or as
  two-byte (UTF-16) text, in any case. Pass the builder's user name, home
  folder and working folders.

Prints what it found, every file with its size and SHA-256, and exits 1 on
the first thing wrong. Standard library only.
"""
import hashlib
import sys
import tarfile
import zipfile

WINDOWS = {"lillignode.exe", "conpty.dll", "OpenConsole.exe", "LICENSE-Microsoft-ConPTY.txt"}
EVERY = {"README.md", "LICENSE", "NOTICE", "TRADEMARKS.md"}


def fail(why):
    print("FAILED: " + why)
    sys.exit(1)


def entries(path):
    """(name, bytes or None for a folder) for each entry, and owner names."""
    if path.endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            return [(i.filename, None if i.is_dir() else z.read(i)) for i in z.infolist()], []
    with tarfile.open(path, "r:gz") as t:
        out, owners = [], []
        for m in t.getmembers():
            owners += [m.uname, m.gname]
            out.append((m.name, t.extractfile(m).read() if m.isfile() else None))
        return out, owners


def main():
    archive, sumfile, words = sys.argv[1], sys.argv[2], [w for w in sys.argv[3:] if w]
    base = archive.replace("\\", "/").rsplit("/", 1)[-1]
    data = open(archive, "rb").read()
    have = hashlib.sha256(data).hexdigest()
    line = open(sumfile, encoding="utf-8").read().split()
    if len(line) != 2 or line[1] != base:
        fail(f"{sumfile} should read '<hash>  {base}'; it reads {' '.join(line)!r}")
    if line[0].lower() != have:
        fail(f"the archive's SHA-256 is {have}, the .sha256 file says {line[0]}")
    print(f"SHA-256 matches its .sha256 file: {have}")

    top = base[: -len(".zip")] if base.endswith(".zip") else base[: -len(".tar.gz")]
    found, owners = entries(archive)
    names = set()
    for name, _ in found:
        if "\\" in name or name.startswith("/") or ".." in name.split("/"):
            fail(f"entry {name!r} has a backslash, an absolute path or '..'")
        if name.rstrip("/").split("/")[0] != top:
            fail(f"entry {name!r} is not under the one top folder {top}/")
        rest = name.rstrip("/")[len(top) + 1 :]
        if rest:
            names.add(rest)
    print(f"One top folder: {top}/")
    want = EVERY | (WINDOWS if base.endswith(".zip") else {"lillignode"})
    if want - names:
        fail(f"missing: {', '.join(sorted(want - names))}")
    if names - want:
        fail(f"not expected: {', '.join(sorted(names - want))}")
    if any(o for o in owners):
        fail(f"the archive names owners: {sorted(set(o for o in owners if o))}")
    if owners:
        print("No owner or group names in the archive's entries")

    hits = []
    for name, body in found:
        if body is None:
            continue
        low8 = body.lower()
        for w in words:
            for form in (w.lower().encode("utf-8"), w.lower().encode("utf-16-le")):
                if form in low8:
                    hits.append(f"{name}: {w!r}")
                    break
        print(f"  {hashlib.sha256(body).hexdigest()}  {len(body):>9,}  {name}")
    print(f"Searched every file for {len(words)} words, plain and two-byte, any case")
    if hits:
        fail("found " + "; ".join(hits))
    print("None found. The archive is fine.")


if __name__ == "__main__":
    main()
