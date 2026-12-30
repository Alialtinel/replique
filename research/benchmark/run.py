"""Run a private split with normal CLI timing and a second, untimed feature audit."""
import argparse
import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

from benchmark import digest, load, plan, plan_digest, require, tokens


def capture(exe, inputs, release, spec, score, mode):
    tracks = [inputs / f"{release}.{lang}.srt" for lang in ("en", "fr")]
    hashes = [digest(p) for p in tracks]
    env = {k: v for k, v in os.environ.items()
           if k.upper() not in ("REPLIQUE_AUDIT", "REPLIQUE_FEATURES", "REPLIQUE_MORE")}
    args = ["--min-score", str(score)]
    if mode != "model":
        args += ["--grouping", mode]
    with tempfile.TemporaryDirectory() as temp:
        dest, audit = Path(temp) / "normal.ass", Path(temp) / "features.ass"
        start = time.perf_counter()
        subprocess.run([exe, *tracks, dest, *args], check=True, env=env)
        elapsed = time.perf_counter() - start
        subprocess.run([exe, *tracks, audit, *args], check=True,
                       env=dict(env, REPLIQUE_AUDIT="1", REPLIQUE_FEATURES="1"))
        require(dest.stat().st_size and digest(dest) == digest(audit), "ASS differs in audit")
        data = load(audit.with_suffix(".audit.json"))
    require(hashes == [digest(p) for p in tracks], "inputs changed during run")
    require(data["minScore"] == score and data.get("grouping", "model") == mode,
            "different settings")
    require(len(data["input"]) == len(data["output"]), "incomplete audit")
    rows = []
    for cue in spec["sample"]:
        require(cue <= len(data["input"]), f"missing {release} cue {cue}")
        row, out = data["input"][cue - 1], data["output"][cue - 1]
        require(row["id"] == cue and row["start"] == out["start"] and row["end"] == out["end"]
                and out["count"] == len(out["links"]), "inconsistent audit")
        rows.append(dict(release=release, cue=cue, en=row["en"], fr=row["fr"] or "",
                         links=out["links"], proposals=[p for p, _ in out["choices"]]))
    return rows, dict(local_ass_s=elapsed, download_s=None, translation_s=None,
                      track_sha256=hashes, full_cues=len(data["input"]))


def run(args):
    manifest = args.folder / "manifest.json"
    frozen = plan_digest(manifest)
    require(frozen == args.frozen.lower(), "manifest changed after reservation")
    selected = plan(load(manifest), args.split)
    rows, timing = [], {}
    for release, spec in selected.items():
        sample, timing[release] = capture(args.exe.resolve(), args.folder / args.split,
                                          release, spec, args.score, args.mode)
        rows.extend(sample)
    result = dict(manifest_sha256=frozen, split=args.split, binary_sha256=digest(args.exe),
                  mode=args.mode, min_score=args.score, timing=timing, cases=rows)
    with args.output.open("x", encoding="utf-8") as file:
        json.dump(result, file, ensure_ascii=False, indent=2)
    if args.blind:
        blank = []
        for row in rows:
            case = {k: row[k] for k in ("release", "cue", "en", "fr")}
            for lang in ("en", "fr"):
                case[lang + "_tokens"] = list(enumerate(tokens(row[lang])))
            blank.append(case)
        with args.blind.open("x", encoding="utf-8") as file:
            json.dump(blank, file, ensure_ascii=False, indent=2)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("frozen", help="predeclared manifest SHA-256")
    parser.add_argument("exe", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--blind", type=Path, help="write sampled cue text and token indices only")
    parser.add_argument("--split", choices=("dev", "test"), default="dev")
    parser.add_argument("--mode", choices=("model", "grammar", "expressions"), default="model")
    parser.add_argument("--score", type=float, default=0.80)
    args = parser.parse_args()
    try:
        run(args)
    except (OSError, KeyError, TypeError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
