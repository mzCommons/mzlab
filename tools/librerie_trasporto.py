"""Optional representations of the library packages. Publication always keeps the original slim."""
import shutil
import subprocess

PROFILES = {f"{prefix}-{pol}" for pol in ("pos", "neg")
            for prefix in ("mzlab-expanded", "msnlib-single", "msnlib-best", "msnlib-same")}


def attach(lib, slim, work, out, example, split, sha256_file):
    if not shutil.which("zstd") or lib["size"] > 512 << 20:
        return
    from librerie_zstd import encode
    packed = work / (lib["id"] + ".mzlt")
    try:
        try:
            packed.write_bytes(encode(slim.read_bytes()))
        except (ValueError, subprocess.CalledProcessError) as exc:
            print(f"::warning::{lib['id']}: keeping slim ({exc})")
            return
        if packed.stat().st_size >= lib["size"]:
            return
        subprocess.run([*example("verify_transport"), str(packed), str(slim), lib["sha256"]], check=True)
        lib["transport"] = {"format": "mzlt/1", "size": packed.stat().st_size, "sha256": sha256_file(packed),
                            "pieces": split(packed, out, lib["id"] + "/zstd")}
    finally:
        packed.unlink(missing_ok=True)


def expanded_sources(sources, libs):
    for lib in libs:
        if lib["id"] not in PROFILES:
            continue
        base = next(f for f in sources if f["id"] == ("mzlab-pos" if lib["polarity"] == 1 else "mzlab-neg"))
        sources.append({**base, "id": lib["id"], "name": lib["name"], "group": "specialised",
                        "description": lib["description"], "license_note": lib["attribution"],
                        "license": base["license"] if lib["profile"] == "expanded" else "CC-BY-4.0"})
