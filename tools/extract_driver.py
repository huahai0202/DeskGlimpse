"""Extract just the pinned Xbox filter from the original installer. No installation."""
import hashlib
import lzma
from pathlib import Path
import sys
import tempfile
import urllib.request

URL = ("https://tencent-android.cdn.flydigi.com/PC/Space%20Station3.0/"
       "FlydigiSpaceStation_setup_3.4.9.5_Release.exe")
INSTALLER = "08962e7584b12518331c68b05a81555e54d8fae1541b81168798f454fbec6796"
DRIVER = "04f6e18f5b08bfee0411e2e75897b7dea74f9baf83148e84dc59516ebab58913"


def extract(source):
    digest = hashlib.sha256()
    for block in iter(lambda: source.read(1024 * 1024), b""):
        digest.update(block)
    if digest.hexdigest() != INSTALLER:
        raise ValueError("Not the expected Flydigi 3.4.9.5 installer")

    # Solid Inno Setup stream. Offsets are specific to the exact build above.
    source.seek(879625)
    decoder = lzma.LZMADecompressor(format=lzma.FORMAT_RAW, filters=[
        dict(id=lzma.FILTER_LZMA1, dict_size=1 << 23)])
    skip = 127172697
    data = bytearray()
    while len(data) < 25528:
        chunk = source.read(131072)
        if not chunk:
            raise ValueError("Truncated source")
        block = decoder.decompress(chunk)
        data.extend(block[skip:])
        skip = max(0, skip - len(block))
    del data[25528:]

    # Restore Inno's relative call/jump transform for this file.
    i = 0
    while i + 4 < len(data):
        if data[i] in (0xe8, 0xe9):
            if data[i+4] in (0, 255):
                x = (int.from_bytes(data[i+1:i+4], "little") - i - 5) & 0xffffff
                data[i+1:i+4] = x.to_bytes(3, "little")
                if x >= 0x800000:
                    data[i+4] ^= 255
            i += 5
        else:
            i += 1
    if hashlib.sha256(data).hexdigest() != DRIVER:
        raise ValueError("Driver verification failed")
    return data


if __name__ == "__main__":
    target = Path("Xbox360Filter64.sys")
    if target.exists():
        raise FileExistsError(target)
    if len(sys.argv) == 2:
        with open(sys.argv[1], "rb") as source:
            binary = extract(source)
    elif len(sys.argv) == 1:
        with tempfile.TemporaryFile() as source:
            print("Downloading Flydigi 3.4.9.5 from the vendor (129 MiB)...")
            with urllib.request.urlopen(URL, timeout=60) as download:
                for chunk in iter(lambda: download.read(1024 * 1024), b""):
                    source.write(chunk)
                    if source.tell() > 135420304:
                        raise ValueError("Unexpected installer size")
            source.seek(0)
            binary = extract(source)
    else:
        sys.exit("Usage: python extract_driver.py [3.4.9.5-installer.exe]")
    with target.open("xb") as output:
        output.write(binary)
    print("Extracted and verified", target.resolve(), "- no driver installed.")
