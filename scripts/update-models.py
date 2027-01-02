#!/usr/bin/env python3
"""Regenerates models.json: pins every model to a Hugging Face revision and records its SHA-256.

Run it only to adopt new model versions, then test before committing the result.
"""
import hashlib
import json
import pathlib
import urllib.request

HF = "https://huggingface.co"
SPEECH = "TelegramMessenger/TinyASR"
# Bundles that would only duplicate a language another bundle already covers.
SKIP = {"en-fa", "en-km"}
# Languages the larger recognizer writes better than the small ones. See "Two recognizers" in docs/architecture.md.
PRECISE = (
    "cs da de el en es fi fr hr hu id it ja ko nl no pl pt ru sk sv tr vi zh"
).split()
OPUS = {
    "opus-en-pt": ("gabrielsmash/opus-mt-tc-big-en-pt-ct2-int8", "pt", ">>pob<<"),
    "opus-en-es": ("CristianRojaas/opus-mt-tc-big-en-es-ct2-int8", "es", None),
    "opus-en-fr": ("VoragoStudios/gct-opus-mt-tc-big-en-fr-ct2", "fr", None),
    "opus-en-it": ("VoragoStudios/gct-opus-mt-tc-big-en-it-ct2", "it", None),
}


def get(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "python"}), timeout=30).read()


def repo(name):
    info = json.loads(get(f"{HF}/api/models/{name}?blobs=true"))
    return info["sha"], {f["rfilename"]: f for f in info["siblings"]}


def entry(name, rev, files, path):
    f = files[path]
    url = f"{HF}/{name}/resolve/{rev}/{path}"
    # Small files are not in LFS, so the API gives no SHA-256 for them.
    sha = (f.get("lfs") or {}).get("sha256") or hashlib.sha256(get(url)).hexdigest()
    return {"url": url, "size": f["size"], "sha256": sha}


def main():
    rev, files = repo(SPEECH)
    one = lambda p: entry(SPEECH, rev, files, f"models/{p}.gz")
    out = {"vad": one("silero_vad.onnx"), "language_id": one("tinylid.bin")}

    def whisper(name, vocabulary):
        rev, files = repo(name)
        return {n: entry(name, rev, files, n) for n in ["config.json", "model.bin", vocabulary]}

    out["language_id_large"] = whisper("Systran/faster-whisper-base", "vocabulary.txt")
    out["speech"] = []
    out["speech_large"] = {
        "languages": PRECISE,
        "files": whisper("Zoont/faster-whisper-large-v3-turbo-int8-ct2", "vocabulary.json"),
    }
    out["translation"] = []
    for path in sorted(files):
        if path.startswith("models/") and path.endswith(".tzf.gz"):
            key = path[len("models/"):-len(".tzf.gz")]
            if key not in SKIP:
                out["speech"].append({"id": key, "languages": key.split("-"), "file": one(f"{key}.tzf")})

    def pack(key, name, spm, **extra):
        rev, files = repo(name)
        names = ["config.json", "model.bin", "shared_vocabulary.json", *spm]
        out["translation"].append({"id": key, **extra, "files": {n: entry(name, rev, files, n) for n in names}})

    for key, (name, target, tag) in OPUS.items():
        pack(key, name, ["source.spm", "target.spm"], source="en", target=target, tag=tag)
    pack("small100", "solavr/small100-ctranslate2-int8", ["sentencepiece.bpe.model"], source=None, target=None, tag=None)

    dest = pathlib.Path(__file__).resolve().parent.parent / "models.json"
    dest.write_text(json.dumps(out, indent=1) + "\n")
    print(f"{dest}: {len(out['speech'])} speech bundles, {len(out['translation'])} translation packs")


if __name__ == "__main__":
    main()
